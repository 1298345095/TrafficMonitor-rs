//! Filesystem failure fixtures shared by unit and integration tests.
use std::{fs, os::windows::fs::OpenOptionsExt, path::Path};
use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

/// Allows reads and writes but prevents replacing/deleting the committed file until dropped.
pub(crate) fn block_replace(path: &Path) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(path)
        .unwrap()
}
