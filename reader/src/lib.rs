mod book;
mod casefold;
mod filters;
mod fs_at;
mod git;
mod moves;
mod preview;
mod store;
pub mod storage;
mod text;
mod titles;
pub mod capture;
pub mod cli;
pub mod commands;
#[cfg(any(target_os = "macos", windows))]
pub mod desktop;
pub mod hook;
pub mod mcp;
mod publish;
pub mod recording;
#[cfg(windows)]
pub mod win_install;

pub use book::Book;
pub use store::{sha256, Error};
