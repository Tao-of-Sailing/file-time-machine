//! The user's display preference is independent of projects and recording.
//! Read without creating anything, including in a panel with no project.
use super::installation::directory;
use crate::fs_at::{self, Dir, Kind};
use crate::publish;
use crate::store::{Error, Result};
use std::{
    io::{self, Read},
    path::PathBuf,
};

pub const FILE: &str = "ui-language.json";
const PARENT: &str = "FileTimeMachinePlugin";
const INVALID: Error = Error::Message("无法保存界面语言，请检查应用偏好文件。");

fn base() -> Result<PathBuf> {
    Ok(fs_at::records_root()?.with_file_name(PARENT))
}

fn parse_locale(tag: &str) -> Option<&'static str> {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return None;
    }
    let head = trimmed.split('.').next().unwrap_or(trimmed);
    let head = head.split('@').next().unwrap_or(head);
    if head.is_empty() || head.eq_ignore_ascii_case("c") || head.eq_ignore_ascii_case("posix") {
        return None;
    }
    let lower = head.to_ascii_lowercase();
    if lower == "zh" || lower.starts_with("zh_") || lower.starts_with("zh-") {
        Some("zh-CN")
    } else {
        Some("en")
    }
}

#[cfg(target_os = "macos")]
fn os_locale() -> Option<String> {
    use std::ffi::{c_char, c_void, CStr};
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> *const c_void;
        fn CFArrayGetCount(arr: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(arr: *const c_void, idx: isize) -> *const c_void;
        fn CFStringGetCString(
            s: *const c_void,
            buf: *mut c_char,
            buf_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFRelease(cf: *const c_void);
    }
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    unsafe {
        let arr = CFLocaleCopyPreferredLanguages();
        if arr.is_null() {
            return None;
        }
        let mut out = None;
        if CFArrayGetCount(arr) > 0 {
            let first = CFArrayGetValueAtIndex(arr, 0);
            if !first.is_null() {
                let mut buf = [0 as c_char; 128];
                if CFStringGetCString(
                    first,
                    buf.as_mut_ptr(),
                    buf.len() as isize,
                    K_CF_STRING_ENCODING_UTF8,
                ) != 0
                {
                    out = CStr::from_ptr(buf.as_ptr()).to_str().ok().map(String::from);
                }
            }
        }
        CFRelease(arr);
        out
    }
}

#[cfg(windows)]
fn os_locale() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 {
        String::from_utf16(&buf[..(n as usize - 1)]).ok()
    } else {
        None
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_locale() -> Option<String> {
    None
}

pub fn system_default() -> &'static str {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if let Some(code) = parse_locale(&value) {
                return code;
            }
        }
    }
    os_locale()
        .as_deref()
        .and_then(parse_locale)
        .unwrap_or("en")
}

fn load(dir: &Dir) -> Result<&'static str> {
    let meta = fs_at::stat_at(dir, FILE)?;
    if meta.kind != Kind::File || meta.links != 1 || meta.size > 7 {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    let file = fs_at::read_at(dir, FILE)?;
    if fs_at::file_info(&file)? != meta {
        return Err(INVALID);
    }
    file.take(8).read_to_end(&mut bytes)?;
    match bytes.as_slice() {
        b"\"en\"" => Ok("en"),
        b"\"zh-CN\"" => Ok("zh-CN"),
        _ => Err(INVALID),
    }
}

pub fn current() -> &'static str {
    base()
        .and_then(|path| directory(&path))
        .and_then(|dir| load(&dir))
        .unwrap_or_else(|_| system_default())
}

pub fn set(value: &str) -> Result<()> {
    if !matches!(value, "zh-CN" | "en") {
        return Err(Error::Message("不支持此界面语言。"));
    }
    let path = base()?;
    let parent = directory(path.parent().ok_or(INVALID)?)?;
    fs_at::mkdir_at(&parent, PARENT)?;
    let dir = fs_at::dir_at(&parent, PARENT)?;
    fs_at::check_writable_storage(&dir)?;
    publish::lock(&dir)?;
    match load(&dir) {
        Ok(existing) if existing == value => return Ok(()),
        Ok(_) => {}
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => {}
        _ => return Err(INVALID),
    }
    publish::replace_json(&dir, FILE, &value).map_err(|_| INVALID)
}

#[cfg(test)]
mod tests {
    use super::parse_locale;

    #[test]
    fn parses_bcp47_and_posix_locales() {
        assert_eq!(parse_locale("zh_CN.UTF-8"), Some("zh-CN"));
        assert_eq!(parse_locale("zh-Hans-CN"), Some("zh-CN"));
        assert_eq!(parse_locale("zh_TW"), Some("zh-CN"));
        assert_eq!(parse_locale("ZH"), Some("zh-CN"));
        assert_eq!(parse_locale("en_US.UTF-8"), Some("en"));
        assert_eq!(parse_locale("ja_JP.UTF-8"), Some("en"));
        assert_eq!(parse_locale("C"), None);
        assert_eq!(parse_locale("C.UTF-8"), None);
        assert_eq!(parse_locale("POSIX"), None);
        assert_eq!(parse_locale(""), None);
    }
}
