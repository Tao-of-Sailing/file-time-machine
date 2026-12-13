use super::{FileInfo, Kind};
use crate::store::{Error, Result};
use std::borrow::Cow;
use std::ffi::{CStr, CString};
use std::fs::File;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub(crate) type Dir = File;
pub(crate) type Client = RawFd;

pub(crate) fn open_dir(path: &Path) -> Result<Dir> {
    Ok(File::options().read(true).custom_flags(DIRECTORY).open(path)?)
}

pub(crate) fn dir_at(dir: &Dir, name: &str) -> Result<Dir> { open_at(dir, name, DIRECTORY) }
pub(crate) fn read_at(dir: &Dir, name: &str) -> Result<File> { open_at(dir, name, READ_FILE) }

pub(crate) fn source_path(path: &Path) -> Result<PathBuf> { Ok(path.canonicalize()?) }
pub(crate) fn hook_source(path: &Path) -> Result<Cow<'_, Path>> { Ok(Cow::Borrowed(path)) }

pub(crate) fn same_location(a: &Path, b: &Path) -> bool {
    a.as_os_str().as_bytes() == b.as_os_str().as_bytes()
}

pub(crate) fn records_root() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Message("找不到本机历史目录"))?;
    let root = PathBuf::from(home).join("Library/Application Support/FileTimeMachineRecords");
    if !root.is_absolute() { return Err(Error::Message("本机历史目录无效")); }
    Ok(root)
}

pub(crate) fn check_writable_storage(dir: &Dir) -> Result<()> {
    let info = dir.metadata()?;
    if info.uid() != unsafe { libc::geteuid() } || info.mode() & 0o022 != 0 {
        return Err(Error::Message("外置历史库必须由当前用户控制"));
    }
    Ok(())
}

pub(crate) fn disconnected(fd: Client) -> bool {
    let mut poll = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    unsafe { libc::poll(&mut poll, 1, 0); }
    poll.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0
}

pub(crate) fn lock(directory: &Dir, write: bool, client: Option<Client>) -> Result<()> {
    let mode = if write { libc::LOCK_EX } else { libc::LOCK_SH };
    let flags = if client.is_some() { mode | libc::LOCK_NB } else { mode };
    loop {
        if unsafe { libc::flock(directory.as_raw_fd(), flags) } == 0 { return Ok(()); }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted { continue; }
        let Some(fd) = client.filter(|_| err.kind() == io::ErrorKind::WouldBlock) else { return Err(err.into()) };
        if disconnected(fd) { return Err(Error::Disconnected); }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

pub(crate) fn unlock(dir: &Dir) -> Result<()> {
    operation(unsafe { libc::flock(dir.as_raw_fd(), libc::LOCK_UN) })
}

pub(crate) fn try_exclusive(dir: &Dir) -> Result<()> {
    operation(unsafe { libc::flock(dir.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) })
}

pub(crate) fn publish_new(dir: &Dir, temp: &str, dest: &str) -> Result<()> {
    let from = c_name(temp)?;
    let to = c_name(dest)?;
    let fd = dir.as_raw_fd();
    #[cfg(target_os = "macos")]
    return operation(unsafe { libc::renameatx_np(fd, from.as_ptr(), fd, to.as_ptr(), libc::RENAME_EXCL) });
    #[cfg(not(target_os = "macos"))]
    operation(unsafe { libc::linkat(fd, from.as_ptr(), fd, to.as_ptr(), 0) })
}

pub(crate) fn replace(dir: &Dir, temp: &str, dest: &str) -> Result<()> {
    let from = c_name(temp)?;
    let to = c_name(dest)?;
    let fd = dir.as_raw_fd();
    operation(unsafe { libc::renameat(fd, from.as_ptr(), fd, to.as_ptr()) })
}

#[cfg(target_os = "macos")]
pub(crate) fn sha1(data: &[u8]) -> Result<[u8; 20]> {
    unsafe extern "C" {
        fn CC_SHA1(input: *const std::ffi::c_void, len: u32, output: *mut u8) -> *mut u8;
    }
    let len = u32::try_from(data.len()).map_err(|_| Error::Message("任务编号无效"))?;
    let mut bytes = [0_u8; 20];
    if unsafe { CC_SHA1(data.as_ptr().cast(), len, bytes.as_mut_ptr()) }.is_null() {
        return Err(Error::Message("无法计算任务编号"));
    }
    Ok(bytes)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn sha1(_: &[u8]) -> Result<[u8; 20]> {
    Err(Error::Message("此构建不支持自动记录"))
}

pub(crate) const DIRECTORY: i32 = libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC;
pub(crate) const READ_FILE: i32 = libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;

pub(crate) fn open_at(dir: &File, name: &str, flags: i32) -> Result<File> {
    if name.is_empty() || name.contains('/') || (name == "." && flags != DIRECTORY) || name == ".." {
        return Err(Error::Message("无法读取此记录"));
    }
    let name = CString::new(name).map_err(|_| Error::Message("无法读取此记录"))?;
    // Hold the owning descriptor throughout openat. Never resolve a child again by absolute path.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags | libc::O_RDONLY) };
    if fd < 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn names(dir: &File) -> Result<Vec<String>> {
    entries(dir, |_| true)
}

pub(crate) fn entries(dir: &File, include: impl Fn(&[u8]) -> bool) -> Result<Vec<String>> {
    struct Entries(*mut libc::DIR);
    impl Drop for Entries {
        fn drop(&mut self) {
            unsafe { libc::closedir(self.0) };
        }
    }
    // Open a separate directory stream anchored to the same descriptor. fdopendir owns it.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), c".".as_ptr(), DIRECTORY | libc::O_RDONLY) };
    if fd < 0 {
        return Err(io::Error::last_os_error().into());
    }
    let stream = unsafe { libc::fdopendir(fd) };
    if stream.is_null() {
        let error = io::Error::last_os_error();
        unsafe { libc::close(fd) };
        return Err(error.into());
    }
    let entries = Entries(stream);
    let mut names = Vec::new();
    loop {
        // macOS and Linux expose errno differently.
        #[cfg(target_os = "macos")]
        let errno = unsafe { libc::__error() };
        #[cfg(target_os = "linux")]
        let errno = unsafe { libc::__errno_location() };
        unsafe { *errno = 0 };
        let entry = unsafe { libc::readdir(entries.0) };
        if entry.is_null() {
            if unsafe { *errno } != 0 {
                return Err(io::Error::last_os_error().into());
            }
            break;
        }
        let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) }.to_bytes();
        if name != b"." && name != b".." && include(name) {
            let name = std::str::from_utf8(name).map_err(|_| Error::Message("文件名不是 UTF-8"))?;
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn c_name(name: &str) -> Result<CString> {
    if name.is_empty() || name.contains('/') || matches!(name, "." | "..") {
        return Err(Error::Message("无效的存储条目名称"));
    }
    CString::new(name).map_err(|_| Error::Message("无效的存储条目名称"))
}

fn operation(result: i32) -> Result<()> {
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error().into()) }
}

pub(crate) fn mkdir_at(dir: &File, name: &str) -> Result<()> {
    match new_dir_at(dir, name) {
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        result => result,
    }
}

pub(crate) fn new_dir_at(dir: &Dir, name: &str) -> Result<()> {
    let name = c_name(name)?;
    operation(unsafe { libc::mkdirat(dir.as_raw_fd(), name.as_ptr(), 0o700) })
}

pub(crate) fn rmdir_at(dir: &Dir, name: &str) -> Result<()> {
    let name = c_name(name)?;
    operation(unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR) })
}

pub(crate) fn removable(dir: &Dir, name: &str) -> Result<()> {
    operation(unsafe { libc::faccessat(dir.as_raw_fd(), c".".as_ptr(), libc::W_OK | libc::X_OK, 0) })?;
    #[cfg(target_os = "macos")]
    {
        let name = c_name(name)?;
        let mut result = MaybeUninit::<libc::stat>::uninit();
        operation(unsafe { libc::fstatat(dir.as_raw_fd(), name.as_ptr(), result.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) })?;
        if unsafe { result.assume_init() }.st_flags & (libc::UF_IMMUTABLE | libc::SF_IMMUTABLE | libc::UF_APPEND | libc::SF_APPEND) != 0 {
            return Err(Error::Message("记录包含锁定的文件，请先核对。"));
        }
    }
    Ok(())
}

pub(crate) fn unlink_at(dir: &File, name: &str) -> Result<()> {
    let name = c_name(name)?;
    match operation(unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) }) {
        Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub(crate) fn create_at(dir: &File, name: &str) -> Result<File> {
    let name = c_name(name)?;
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags, 0o600 as libc::c_uint) };
    if fd < 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn identity(directory: &File) -> Result<(u64, u64)> {
    let meta = directory.metadata()?;
    Ok((meta.dev(), meta.ino()))
}

pub(crate) fn ancestor(dir: &File, target: (u64, u64)) -> Result<bool> {
    let mut cursor = dir.try_clone()?;
    loop {
        let here = identity(&cursor)?;
        if here == target {
            return Ok(true);
        }
        // Walk parent descriptors to catch path aliases on case-insensitive volumes.
        let fd = unsafe { libc::openat(cursor.as_raw_fd(), c"..".as_ptr(), DIRECTORY | libc::O_RDONLY) };
        if fd < 0 {
            return Err(io::Error::last_os_error().into());
        }
        let parent = unsafe { File::from_raw_fd(fd) };
        if identity(&parent)? == here {
            return Ok(false);
        }
        cursor = parent;
    }
}


fn kind(mode: libc::mode_t) -> Kind {
    match mode & libc::S_IFMT {
        libc::S_IFREG => Kind::File,
        libc::S_IFDIR => Kind::Directory,
        libc::S_IFLNK => Kind::Link,
        _ => Kind::Other,
    }
}

pub(crate) fn stat_at(dir: &Dir, name: &str) -> Result<FileInfo> {
    let name = c_name(name)?;
    let mut result = MaybeUninit::<libc::stat>::uninit();
    if unsafe { libc::fstatat(dir.as_raw_fd(), name.as_ptr(), result.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    let stat = unsafe { result.assume_init() };
    Ok(FileInfo {
        kind: kind(stat.st_mode), identity: (stat.st_dev as u64, stat.st_ino as u64),
        size: stat.st_size as u64, links: stat.st_nlink as u64, hidden: false,
        modified: (stat.st_mtime, stat.st_mtime_nsec), changed: (stat.st_ctime, stat.st_ctime_nsec),
    })
}

pub(crate) fn file_info(file: &File) -> Result<FileInfo> {
    let stat = file.metadata()?;
    Ok(FileInfo {
        kind: kind(stat.mode() as libc::mode_t), identity: (stat.dev(), stat.ino()),
        size: stat.len(), links: stat.nlink(), hidden: false,
        modified: (stat.mtime(), stat.mtime_nsec()), changed: (stat.ctime(), stat.ctime_nsec()),
    })
}

pub(crate) fn free_bytes(dir: &Dir) -> Result<u64> {
    let mut buffer = MaybeUninit::uninit();
    operation(unsafe { libc::fstatvfs(dir.as_raw_fd(), buffer.as_mut_ptr()) })?;
    let space = unsafe { buffer.assume_init() };
    Ok((space.f_bavail as u64).saturating_mul(space.f_frsize as u64))
}

pub(crate) fn allocated(dir: &Dir, name: &str) -> Result<u64> {
    let name = c_name(name)?;
    let mut buffer = MaybeUninit::uninit();
    operation(unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            buffer.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    })?;
    let stat = unsafe { buffer.assume_init() };
    if kind(stat.st_mode) != Kind::File {
        return Err(Error::Message("存储条目必须是普通文件"));
    }
    Ok((stat.st_blocks as u64).saturating_mul(512))
}

// Only clone a previously stored, private, regular object. Its name, inode
// and bytes are never modified. Publication still uses an exclusive rename.
#[cfg(target_os = "macos")]
pub(crate) fn clone_version(dir: &Dir, base: &str, dest: &str, data: &[u8]) -> Result<Option<u64>> {
    use std::os::unix::fs::FileExt;
    let old = read_at(dir, base)?;
    let meta = old.metadata()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o7777 != 0o600
        || meta.len().abs_diff(data.len() as u64) > data.len() as u64 / 2
    {
        return Ok(None);
    }
    let temp = format!("{}.tmp", uuid::Uuid::new_v4().simple());
    let name = c_name(&temp)?;
    const CLONE_NOOWNERCOPY: u32 = 0x0002; // <sys/clonefile.h>
    if unsafe { libc::fclonefileat(old.as_raw_fd(), dir.as_raw_fd(), name.as_ptr(), CLONE_NOOWNERCOPY) } != 0
    {
        return Ok(None);
    }
    let update = (|| {
        let copy = open_at(dir, &temp, READ_FILE | libc::O_RDWR)?;
        let info = copy.metadata()?;
        if !info.is_file()
            || info.nlink() != 1
            || info.ino() == meta.ino()
            || info.len() != meta.len()
            || info.uid() != meta.uid()
            || info.mode() & 0o7777 != 0o600
        {
            return Err(Error::Message("临时对象不安全"));
        }
        const BLOCK: usize = 16384;
        let mut block = [0u8; BLOCK];
        let mut read = 0;
        for (i, bytes) in data.chunks(block.len()).enumerate() {
            let offset = (i * BLOCK) as u64;
            if offset + bytes.len() as u64 <= meta.len() {
                copy.read_exact_at(&mut block[..bytes.len()], offset)?;
                read += bytes.len() as u64;
                if bytes == &block[..bytes.len()] {
                    continue;
                }
            }
            copy.write_all_at(bytes, offset)?;
        }
        copy.set_len(data.len() as u64)?;
        // Validate the complete ordinary file, independently of chunk selection.
        for (i, bytes) in data.chunks(block.len()).enumerate() {
            copy.read_exact_at(&mut block[..bytes.len()], (i * BLOCK) as u64)?;
            if bytes != &block[..bytes.len()] {
                return Err(Error::Message("原文校验失败"));
            }
        }
        if identity(&copy)? != stat_at(dir, &temp)?.identity {
            return Err(Error::Message("临时对象已变化"));
        }
        publish_new(dir, &temp, dest)?;
        Ok(Some(read + data.len() as u64))
    })();
    unlink_at(dir, &temp)?;
    update
}

// st_blocks can double count APFS extents shared by clones and snapshots.
#[cfg(target_os = "macos")]
pub(crate) fn private_bytes(dir: &Dir, name: &str) -> Option<u64> {
    let mut attrs = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: libc::ATTR_CMNEXT_PRIVATESIZE,
    };
    let name = c_name(name).ok()?;
    // The four-byte length and five returned attribute groups precede off_t.
    let mut result = [0u32; 8];
    let status = unsafe {
        libc::getattrlistat(
            dir.as_raw_fd(),
            name.as_ptr(),
            (&mut attrs as *mut libc::attrlist).cast(),
            result.as_mut_ptr().cast(),
            std::mem::size_of_val(&result),
            (libc::FSOPT_ATTR_CMN_EXTENDED | libc::FSOPT_NOFOLLOW) as _,
        )
    };
    if status != 0 || result[0] != 32 || result[5] & libc::ATTR_CMNEXT_PRIVATESIZE == 0 {
        return None;
    }
    Some(u64::from(result[6]) | u64::from(result[7]) << 32)
}
