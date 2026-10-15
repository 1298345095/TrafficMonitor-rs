//! The desktop user's independent data location and basic run records.
#![allow(unsafe_code, reason = "audited shell known-folder allocation boundary")]

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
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
        fs::create_dir_all(root.join("logs"))?;
        Ok(Self { root })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}

pub struct RunLog {
    file: File,
    path: PathBuf,
    run_id: String,
}

impl RunLog {
    /// Starts a separate diagnostic record for one run.
    ///
    /// # Errors
    /// Returns an error if the run record cannot be created or written.
    #[allow(
        clippy::unnecessary_debug_formatting,
        reason = "quote and escape the path in the single-line log field"
    )]
    pub fn start(data: &UserData) -> io::Result<Self> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let run_id = format!(
            "{}-{}-{}",
            timestamp_millis(),
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let path = data.root.join("logs").join(format!("desktop-{run_id}.log"));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut run = Self { file, path, run_id };
        run.event("start", &format!("data_dir={:?}", data.root))?;
        Ok(run)
    }

    /// Records an orderly application shutdown. This is deliberately not done by `Drop`.
    ///
    /// # Errors
    /// Returns an error when the exit record cannot be persisted.
    pub fn normal_exit(&mut self) -> io::Result<()> {
        self.event("normal_exit", "result=ok")
    }

    #[must_use]
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn event(&mut self, event: &str, details: &str) -> io::Result<()> {
        writeln!(
            self.file,
            "timestamp_unix_ms={} level=INFO version={} run_id={} pid={} module=desktop event={event} {details}",
            timestamp_millis(),
            env!("CARGO_PKG_VERSION"),
            self.run_id,
            std::process::id(),
        )?;
        self.file.flush()
    }
}

fn timestamp_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
