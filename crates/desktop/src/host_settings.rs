//! Import orchestration for confirmed, immutable snapshots of the original host's settings.
//!
//! INI syntax belongs to `legacy_ini`; candidate mapping points into feature models. Receipt
//! persistence, explicit commits, retained-value promotion and reports have separate boundaries.
//! Native windows call this facade; source files are opened only by `HostSettingsImport::read`.
use crate::{display_settings::DisplaySettings, user_data::UserData};
use std::path::PathBuf;

mod candidates;
mod commit;
mod errors;
mod policy;
mod receipt;
mod report;
mod retained;
mod snapshot;
mod taskbar_target;

pub use errors::windows_error;

#[derive(Clone, Debug)]
pub struct ImportedPreference {
    pub section: String,
    pub key: String,
    pub value: String,
    pub status: String,
    /// Whether the legacy INI lookup selects this entry, regardless of its import outcome.
    pub effective: bool,
}
impl ImportedPreference {
    const fn effective(&self) -> bool {
        self.effective
    }
}

pub struct HostSettingsImport {
    pub source: PathBuf,
    pub source_bytes: Vec<u8>,
    pub encoding: String,
    pub entries: Vec<ImportedPreference>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReimportPolicy {
    PreserveChanges,
    ReplaceChanges,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "independent feature groups report their application outcomes"
)]
pub struct SettingsImportResult {
    pub appearance_applied: bool,
    pub ranking_options_applied: bool,
    pub skins_applied: bool,
    pub floating_applied: bool,
    /// Preference file saved; the desktop separately reports resource/Shell application.
    pub tray_applied: bool,
    pub summary: String,
    pub display: Option<DisplaySettings>,
    pub notifications_applied: bool,
    pub updates_applied: bool,
    pub login_applied: bool,
    pub windows_error: Option<i32>,
    /// Actual validation/save/application failures, independent of source names and values.
    pub has_failures: bool,
}

pub struct HostSettingsStore {
    root: PathBuf,
}

impl HostSettingsStore {
    #[must_use]
    pub fn new(data: &UserData) -> Self {
        Self {
            root: data.root().to_owned(),
        }
    }
}
