//! The desktop user's independent data location and basic run records.
#![allow(unsafe_code, reason = "audited shell known-folder allocation boundary")]

pub use crate::diagnostics::RunLog;
use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
};

pub struct UserData {
    root: PathBuf,
}

impl UserData {
    /// Opens the current desktop user's app data, independent of the original application.
    ///
    /// # Errors
    /// Returns the known-folder or filesystem error when data cannot be accessed.
    pub fn open() -> io::Result<Self> {
        // SAFETY: this well-known folder requires no token override. The returned allocation
        // is copied and freed immediately, before any fallible filesystem operation.
        let folder = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
            .map_err(io::Error::other)?;
        // SAFETY: a successful known-folder query owns a null-terminated UTF-16 allocation.
        let root = PathBuf::from(OsString::from_wide(unsafe { folder.as_wide() }))
            .join("TrafficMonitor-rs");
        // SAFETY: folder was allocated by the shell for the caller with the COM allocator.
        unsafe { CoTaskMemFree(Some(folder.0.cast())) };
        Self::open_at(root)
    }

    /// Opens an explicit independent data root (for portable callers and isolated checks).
    ///
    /// # Errors
    /// Returns an error if the diagnostic directory cannot be created.
    pub fn open_at(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().to_owned();
        fs::create_dir_all(root.join("logs"))?;
        Ok(Self { root })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl AsRef<Path> for UserData {
    fn as_ref(&self) -> &Path {
        self.root()
    }
}
