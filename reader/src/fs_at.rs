#[cfg(unix)]
#[path = "fs_unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "fs_windows.rs"]
mod platform;
pub(crate) use platform::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Directory,
    Link,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileInfo {
    pub kind: Kind,
    pub identity: (u64, u64),
    pub size: u64,
    pub links: u64,
    pub hidden: bool,
    pub modified: (i64, i64),
    pub changed: (i64, i64),
}
