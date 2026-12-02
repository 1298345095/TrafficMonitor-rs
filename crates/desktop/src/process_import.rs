//! Explicit, read-only `ProcessNetMonitor` source snapshots. Confirmation never rereads a source.
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
mod history;
mod settings;
mod worker;
pub use history::ProcessHistoryImport;
pub use settings::{ProcessSettingsImport, SettingsPolicy};
pub use worker::{ImportCommit, ImportReply, PreparedImport, ProcessImportWorker};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct LegacyClock {
    pub wall_unix_ms: u64,
    pub uptime_ms: u64,
}
impl LegacyClock {
    /// # Errors
    /// Reports an unavailable Unix clock.
    pub fn now() -> io::Result<Self> {
        Ok(Self {
            wall_unix_ms: u64::try_from(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(io::Error::other)?
                    .as_millis(),
            )
            .map_err(io::Error::other)?,
            uptime_ms: uptime_ms(),
        })
    }
}
#[allow(
    unsafe_code,
    reason = "GetTickCount64 has no pointer or resource contract"
)]
fn uptime_ms() -> u64 {
    // SAFETY: this system counter has no arguments or ownership requirements.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}
pub struct ProcessImport {
    pub settings: io::Result<ProcessSettingsImport>,
    pub history: io::Result<ProcessHistoryImport>,
}
impl ProcessImport {
    #[must_use]
    pub fn read(directory: &Path, clock: LegacyClock) -> Self {
        Self {
            settings: ProcessSettingsImport::read(&directory.join("settings.json")),
            history: ProcessHistoryImport::read(&directory.join("history.dat"), clock),
        }
    }
    #[must_use]
    pub fn summary(&self) -> String {
        crate::localization::format(
            "ui.settings_history_one_legacy_history_snapshot_replaces_the_previous_import_native_observa",
            &[
                &self
                    .settings
                    .as_ref()
                    .map_or_else(ToString::to_string, ProcessSettingsImport::summary),
                &self
                    .history
                    .as_ref()
                    .map_or_else(ToString::to_string, ProcessHistoryImport::summary),
            ],
        )
    }
}
fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}
fn at(path: &Path, error: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{}: {error}", path.display()))
}
fn read_source(path: &Path, limit: u64) -> io::Result<(PathBuf, Vec<u8>)> {
    let result = (|| {
        let source = fs::canonicalize(path)?;
        let mut bytes = Vec::new();
        fs::File::open(&source)?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(invalid("source exceeds supported size limit"));
        }
        Ok((source, bytes))
    })();
    result.map_err(|e| at(path, e))
}
