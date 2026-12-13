use super::{FileInfo, Kind};
use crate::store::{Error, Result};
use std::borrow::Cow;
use std::ffi::{c_void, OsStr};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, RawHandle};
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, ERROR_BROKEN_PIPE, ERROR_NO_DATA,
    ERROR_PIPE_NOT_CONNECTED, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Security::{EqualSid, GetAce, GetTokenInformation, IsWellKnownSid, TokenUser,
    WinBuiltinAdministratorsSid, WinCreatorOwnerSid, WinLocalSystemSid, ACE_HEADER, ACL,
    DACL_SECURITY_INFORMATION, INHERIT_ONLY_ACE, OWNER_SECURITY_INFORMATION, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows_sys::Win32::Security::Cryptography::{BCryptCloseAlgorithmProvider, BCryptHash,
    BCryptOpenAlgorithmProvider, BCRYPT_SHA1_ALGORITHM};
use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, GetFileInformationByHandleEx,
    GetFileType, FileBasicInfo, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM, FILE_BASIC_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK, FILE_TYPE_PIPE};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken,
    ReleaseMutex, WaitForSingleObject};

pub(crate) type Client = RawHandle;
const NO_FOLLOW: u32 = FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS;
const PATH_ERROR: Error = Error::Message("请选择本机磁盘上的普通目录或文件，跳过链接和重解析点");
const STORAGE_ERROR: Error = Error::Message("外置历史库必须由当前用户控制");

struct PinnedDirectory {
    file: File,
    path: PathBuf,
    // Holding every ancestor without FILE_SHARE_DELETE keeps later child operations anchored.
    parent: Option<Arc<PinnedDirectory>>,
}

pub(crate) struct Dir {
    pinned: Arc<PinnedDirectory>,
    held: Mutex<Option<HeldMutex>>,
}

struct HeldMutex(usize);
impl Drop for HeldMutex {
    fn drop(&mut self) {
        let handle = self.0 as HANDLE;
        unsafe {
            ReleaseMutex(handle);
            CloseHandle(handle);
        }
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

fn result(ok: i32) -> Result<()> {
    if ok == 0 { Err(io::Error::last_os_error().into()) } else { Ok(()) }
}

fn open_metadata(path: &Path, share: u32) -> Result<File> {
    Ok(OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(share).custom_flags(NO_FOLLOW).open(path)?)
}

fn pin(path: PathBuf, parent: Option<Arc<PinnedDirectory>>) -> Result<Arc<PinnedDirectory>> {
    let file = open_metadata(&path, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
    if file_info(&file)?.kind != Kind::Directory { return Err(PATH_ERROR); }
    Ok(Arc::new(PinnedDirectory { file, path, parent }))
}

fn dir(pinned: Arc<PinnedDirectory>) -> Dir {
    Dir { pinned, held: Mutex::new(None) }
}

pub(crate) fn open_dir(path: &Path) -> Result<Dir> {
    let absolute = std::path::absolute(path)?;
    let mut parts = absolute.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return Err(PATH_ERROR) };
    if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        || parts.next() != Some(Component::RootDir) {
        return Err(PATH_ERROR);
    }
    let mut root = PathBuf::from(prefix.as_os_str());
    root.push("\\");
    let mut pinned = pin(root, None)?;
    for part in parts {
        let Component::Normal(name) = part else { return Err(PATH_ERROR) };
        let name = name.to_str().ok_or(PATH_ERROR)?;
        let path = child(&pinned, name)?;
        pinned = pin(path, Some(pinned))?;
    }
    Ok(dir(pinned))
}

fn child(parent: &PinnedDirectory, name: &str) -> Result<PathBuf> {
    if name.is_empty() || matches!(name, "." | "..") || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '\0', '*', '?', '<', '>', '|', '"'])
    {
        return Err(PATH_ERROR);
    }
    Ok(parent.path.join(name))
}

pub(crate) fn dir_at(parent: &Dir, name: &str) -> Result<Dir> {
    if name == "." { return Ok(dir(Arc::clone(&parent.pinned))); }
    let path = child(&parent.pinned, name)?;
    Ok(dir(pin(path, Some(Arc::clone(&parent.pinned)))?))
}

pub(crate) fn entries(dir: &Dir, include: impl Fn(&[u8]) -> bool) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(&dir.pinned.path)? {
        let name = entry?.file_name().into_string().map_err(|_| Error::Message("文件名不是有效 Unicode"))?;
        if include(name.as_bytes()) { names.push(name); }
    }
    names.sort();
    Ok(names)
}

pub(crate) fn names(dir: &Dir) -> Result<Vec<String>> { entries(dir, |_| true) }

pub(crate) fn read_at(dir: &Dir, name: &str) -> Result<File> {
    let file = OpenOptions::new().read(true).custom_flags(NO_FOLLOW)
        .open(child(&dir.pinned, name)?)?;
    if file_info(&file)?.kind != Kind::File { return Err(PATH_ERROR); }
    Ok(file)
}

pub(crate) fn create_at(dir: &Dir, name: &str) -> Result<File> {
    Ok(OpenOptions::new().read(true).write(true).create_new(true).custom_flags(NO_FOLLOW)
        .open(child(&dir.pinned, name)?)?)
}

pub(crate) fn mkdir_at(dir: &Dir, name: &str) -> Result<()> {
    match new_dir_at(dir, name) {
        Err(Error::Io(err)) if err.kind()==io::ErrorKind::AlreadyExists => Ok(()),
        result => result,
    }
}

pub(crate) fn new_dir_at(dir: &Dir, name: &str) -> Result<()> {
    Ok(fs::create_dir(child(&dir.pinned, name)?)?)
}

pub(crate) fn rmdir_at(dir: &Dir, name: &str) -> Result<()> {
    Ok(fs::remove_dir(child(&dir.pinned, name)?)?)
}

pub(crate) fn removable(dir: &Dir, name: &str) -> Result<()> {
    let file = OpenOptions::new().access_mode(0x0001_0000) // DELETE, without disposition
        .custom_flags(NO_FOLLOW).open(child(&dir.pinned, name)?)?;
    if file.metadata()?.permissions().readonly() { return Err(STORAGE_ERROR); }
    Ok(())
}

pub(crate) fn unlink_at(dir: &Dir, name: &str) -> Result<()> {
    match fs::remove_file(child(&dir.pinned, name)?) {
        Err(err) if err.kind()==io::ErrorKind::NotFound => Ok(()),
        result => Ok(result?),
    }
}

pub(crate) fn publish_new(dir: &Dir, from: &str, to: &str) -> Result<()> {
    Ok(fs::hard_link(child(&dir.pinned, from)?, child(&dir.pinned, to)?)?)
}

pub(crate) fn replace(dir: &Dir, from: &str, to: &str) -> Result<()> {
    Ok(fs::rename(child(&dir.pinned, from)?, child(&dir.pinned, to)?)?)
}

pub(crate) fn stat_at(dir: &Dir, name: &str) -> Result<FileInfo> {
    let file = open_metadata(&child(&dir.pinned, name)?, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)?;
    file_info(&file)
}

pub(crate) fn file_info(file: &File) -> Result<FileInfo> {
    let mut data = BY_HANDLE_FILE_INFORMATION::default();
    let mut times = FILE_BASIC_INFO::default();
    let handle = file.as_raw_handle();
    result(unsafe { GetFileInformationByHandle(handle, &mut data) })?;
    result(unsafe { GetFileInformationByHandleEx(handle, FileBasicInfo, (&mut times as *mut FILE_BASIC_INFO).cast(),
        size_of::<FILE_BASIC_INFO>() as u32) })?;
    let attr = data.dwFileAttributes;
    let kind = if unsafe { GetFileType(handle) } != FILE_TYPE_DISK { Kind::Other }
        else if attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 { Kind::Link }
        else if attr & FILE_ATTRIBUTE_DIRECTORY != 0 { Kind::Directory }
        else { Kind::File };
    Ok(FileInfo {
        kind, identity: (data.dwVolumeSerialNumber.into(), combine(data.nFileIndexHigh, data.nFileIndexLow)),
        size: combine(data.nFileSizeHigh, data.nFileSizeLow), links: data.nNumberOfLinks.into(),
        hidden: attr & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0,
        modified: (times.LastWriteTime, 0), changed: (times.ChangeTime, 0),
    })
}

fn combine(high: u32, low: u32) -> u64 { (u64::from(high) << 32) | u64::from(low) }

pub(crate) fn identity(dir: &Dir) -> Result<(u64,u64)> { Ok(file_info(&dir.pinned.file)?.identity) }

pub(crate) fn ancestor(dir: &Dir, target: (u64,u64)) -> Result<bool> {
    let mut next = Some(dir.pinned.as_ref());
    while let Some(current) = next {
        if file_info(&current.file)?.identity == target { return Ok(true); }
        next = current.parent.as_deref();
    }
    Ok(false)
}

pub(crate) fn source_path(path: &Path) -> Result<PathBuf> {
    let dir = open_dir(path)?;
    Ok(dir.pinned.path.canonicalize()?)
}

pub(crate) fn hook_source(path: &Path) -> Result<Cow<'_,Path>> {
    if !path.is_absolute() { return Err(PATH_ERROR); }
    Ok(Cow::Owned(source_path(path)?))
}

pub(crate) fn same_location(path: &Path, resolved: &Path) -> bool {
    source_path(path).is_ok_and(|p| p == resolved)
}

pub(crate) fn records_root() -> Result<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .filter(|path| path.is_absolute()).ok_or(Error::Message("找不到本机历史目录"))?;
    Ok(dir.join("FileTimeMachineRecords"))
}

pub(crate) fn check_writable_storage(dir: &Dir) -> Result<()> {
    struct FreeSecurity(*mut c_void);
    impl Drop for FreeSecurity {
        fn drop(&mut self) { unsafe { LocalFree(self.0); } }
    }
    struct CloseToken(HANDLE);
    impl Drop for CloseToken {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }
    let mut token = null_mut();
    result(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    let token = CloseToken(token);
    let mut size = 0_u32;
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut size); }
    if size == 0 { return Err(STORAGE_ERROR); }
    let mut buffer = vec![0_usize; (size as usize).div_ceil(size_of::<usize>())];
    result(unsafe { GetTokenInformation(token.0, TokenUser, buffer.as_mut_ptr().cast(), size, &mut size) })?;
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() }.User.Sid;
    let security = OpenOptions::new().access_mode(0x0002_0000) // READ_CONTROL
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).custom_flags(NO_FOLLOW).open(&dir.pinned.path)?;
    let (mut owner, mut acl, mut descriptor) = (null_mut(), null_mut::<ACL>(), null_mut());
    let code = unsafe { GetSecurityInfo(security.as_raw_handle(), SE_FILE_OBJECT,
        OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner, null_mut(),
        &mut acl, null_mut(), &mut descriptor) };
    if code != 0 { return Err(io::Error::from_raw_os_error(code as i32).into()); }
    let _guard = FreeSecurity(descriptor);
    if owner.is_null() || acl.is_null() || unsafe { EqualSid(owner, user) } == 0 { return Err(STORAGE_ERROR); }
    for index in 0..u32::from(unsafe { (*acl).AceCount }) {
        let mut entry = null_mut();
        result(unsafe { GetAce(acl, index, &mut entry) })?;
        let header = unsafe { &*entry.cast::<ACE_HEADER>() };
        if u32::from(header.AceFlags) & INHERIT_ONLY_ACE != 0 { continue; }
        if matches!(header.AceType, 1 | 6 | 10 | 12) { continue; } // deny ACEs
        if header.AceSize < 12 { return Err(STORAGE_ERROR); }
        let mask = unsafe { *entry.cast::<u32>().add(1) };
        const WRITE: u32 = 0x500d_0156; // generic write/all, write fields, delete, write DAC/owner
        if mask & WRITE == 0 { continue; }
        if header.AceType != 0 { return Err(STORAGE_ERROR); }
        let sid = unsafe { entry.cast::<u32>().add(2).cast() };
        let allowed = unsafe { EqualSid(user, sid) != 0 ||
            [WinLocalSystemSid, WinBuiltinAdministratorsSid, WinCreatorOwnerSid].iter()
                .any(|&id| IsWellKnownSid(sid,id) != 0) };
        if !allowed { return Err(STORAGE_ERROR); }
    }
    Ok(())
}

pub(crate) fn lock(dir: &Dir, _write: bool, client: Option<Client>) -> Result<()> {
    acquire(dir, client, true)
}

pub(crate) fn try_exclusive(dir: &Dir) -> Result<()> {
    acquire(dir, None, false)
}

fn acquire(dir: &Dir, client: Option<Client>, wait: bool) -> Result<()> {
    let (volume, file) = identity(dir)?;
    // A kernel mutex uses no on-disk marker and is released if a hook is interrupted.
    let name = wide(OsStr::new(&format!("Global\\FileTimeMachine-{volume:x}-{file:x}")));
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if handle.is_null() { return Err(io::Error::last_os_error().into()); }
    loop {
        let ready = unsafe { WaitForSingleObject(handle, if wait { 25 } else { 0 }) };
        if matches!(ready, WAIT_OBJECT_0 | WAIT_ABANDONED) {
            let mut lock = dir.held.lock().map_err(|_| STORAGE_ERROR)?;
            *lock = Some(HeldMutex(handle as usize));
            return Ok(());
        }
        if ready != WAIT_TIMEOUT || !wait {
            let err = io::Error::last_os_error();
            unsafe { CloseHandle(handle); }
            return Err(err.into());
        }
        if client.is_some_and(disconnected) {
            unsafe { CloseHandle(handle); }
            return Err(Error::Disconnected);
        }
    }
}

pub(crate) fn disconnected(client: Client) -> bool {
    if unsafe { GetFileType(client) } != FILE_TYPE_PIPE { return false; }
    let available = unsafe { PeekNamedPipe(client, null_mut(), 0, null_mut(), null_mut(), null_mut()) };
    available==0 && io::Error::last_os_error().raw_os_error().is_some_and(|code| matches!(
        code as u32, ERROR_BROKEN_PIPE | ERROR_NO_DATA | ERROR_PIPE_NOT_CONNECTED
    ))
}

pub(crate) fn unlock(dir: &Dir) -> Result<()> {
    drop(dir.held.lock().map_err(|_| STORAGE_ERROR)?.take());
    Ok(())
}

pub(crate) fn sha1(data: &[u8]) -> Result<[u8;20]> {
    let len = u32::try_from(data.len()).map_err(|_| Error::Message("任务编号无效"))?;
    let mut provider = null_mut();
    let mut output = [0_u8;20];
    let err = Error::Message("无法计算任务编号");
    if unsafe { BCryptOpenAlgorithmProvider(&mut provider, BCRYPT_SHA1_ALGORITHM, null(), 0) } < 0 {
        return Err(err);
    }
    let status = unsafe { BCryptHash(provider, null(), 0, data.as_ptr(), len, output.as_mut_ptr(), 20) };
    unsafe { BCryptCloseAlgorithmProvider(provider, 0); }
    if status < 0 { return Err(err); }
    Ok(output)
}

pub(crate) fn free_bytes(dir: &Dir) -> Result<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path = wide(dir.pinned.path.as_os_str());
    let mut bytes = 0;
    result(unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) })?;
    Ok(bytes)
}

// Only hint compression on our own newly created object. A volume without
// transparent compression just continues with ordinary writes.
pub(crate) fn compress_text(file: &File) {
    use windows_sys::Win32::Storage::FileSystem::COMPRESSION_FORMAT_DEFAULT;
    use windows_sys::Win32::System::{Ioctl::FSCTL_SET_COMPRESSION, IO::DeviceIoControl};
    let mut returned = 0;
    let format = COMPRESSION_FORMAT_DEFAULT;
    unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_COMPRESSION,
            (&format as *const u16).cast(),
            size_of::<u16>() as u32,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        );
    }
}

pub(crate) fn allocated(dir: &Dir, name: &str) -> Result<u64> {
    use windows_sys::Win32::Storage::FileSystem::{FileStandardInfo, FILE_STANDARD_INFO};
    let file = open_metadata(
        &child(&dir.pinned, name)?,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )?;
    if file_info(&file)?.kind != Kind::File {
        return Err(PATH_ERROR);
    }
    use windows_sys::Win32::Storage::FileSystem::{FileCompressionInfo, FILE_COMPRESSION_INFO};
    let mut size = FILE_COMPRESSION_INFO::default();
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileCompressionInfo,
            (&mut size as *mut FILE_COMPRESSION_INFO).cast(),
            size_of::<FILE_COMPRESSION_INFO>() as u32,
        )
    } != 0
        && size.CompressionFormat != 0
    {
        return Ok(size.CompressedFileSize.max(0) as u64);
    }
    let mut data = FILE_STANDARD_INFO::default();
    result(unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileStandardInfo,
            (&mut data as *mut FILE_STANDARD_INFO).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    })?;
    Ok(data.AllocationSize.max(0) as u64)
}
