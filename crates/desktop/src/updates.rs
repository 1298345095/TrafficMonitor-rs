//! Rust-project release checks. No source is assumed and no software is downloaded.
use std::{
    fs, io,
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSettings {
    pub check_at_startup: bool,
    pub source: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_at_startup: true,
            source: String::new(),
        }
    }
}

impl UpdateSettings {
    /// Loads the desktop user's saved update preference; a new profile checks at startup.
    /// # Errors
    /// Returns invalid data or filesystem errors instead of silently replacing settings.
    pub fn load(directory: &Path) -> io::Result<Self> {
        let bytes = match fs::read(directory.join("updates.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        Ok(Self {
            check_at_startup: value["check_at_startup"].as_bool().ok_or_else(|| {
                io::Error::other(crate::localization::text(
                    "ui.the_startup_check_setting_is_missing",
                ))
            })?,
            source: value["source"]
                .as_str()
                .ok_or_else(|| {
                    io::Error::other(crate::localization::text(
                        "ui.the_release_source_setting_is_missing",
                    ))
                })?
                .into(),
        })
    }

    /// Saves preferences in the supplied desktop user-data directory.
    /// # Errors
    /// Returns filesystem errors without applying the preference in memory.
    pub fn save(&self, directory: &Path) -> io::Result<()> {
        let value =
            serde_json::json!({"check_at_startup": self.check_at_startup, "source": self.source});
        let temporary = directory.join("updates.json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
        fs::rename(temporary, directory.join("updates.json"))
    }
}

/// A single detached check. Dropping it never waits on the network or touches an HWND.
pub struct UpdateCheck(Receiver<UpdateStatus>);

impl UpdateCheck {
    #[must_use]
    pub fn at_startup(settings: &UpdateSettings) -> Option<Self> {
        settings
            .check_at_startup
            .then(|| Self::start(settings.source.clone()))
    }

    #[must_use]
    pub fn start(source: String) -> Self {
        let (sender, receiver) = mpsc::channel();
        let failure_sender = sender.clone();
        if let Err(error) = thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let result = check_release(Some(&source), env!("CARGO_PKG_VERSION"));
                let _ = sender.send(result);
            })
        {
            let _ = failure_sender.send(UpdateStatus::Unavailable {
                reason: error.to_string(),
            });
        }
        Self(receiver)
    }

    /// Polls without blocking the desktop message loop.
    #[must_use]
    pub fn poll(&self) -> Option<UpdateStatus> {
        match self.0.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(UpdateStatus::Unavailable {
                reason: crate::localization::text(
                    "ui.the_update_check_worker_ended_without_a_result",
                )
                .into(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    SourceUnconfigured,
    Latest,
    NewVersion { version: String },
    Unavailable { reason: String },
}

impl UpdateStatus {
    #[must_use]
    pub fn display_text(&self) -> String {
        match self {
            Self::SourceUnconfigured => crate::localization::text("ui.no_source_is_configured_this_project_has_no_confirmed_rust_release_url_use_only_a_releas").into(),
            Self::Latest => crate::localization::text("ui.up_to_date_relative_to_the_configured_source").into(),
            Self::NewVersion { version } => crate::localization::format("ui.new_version_use_the_confirmed_project_release_channel_this_program_does_not_download_or", &[version]),
            Self::Unavailable { reason } => crate::localization::format("ui.could_not_check_basic_monitoring_continues_try_again_later", &[reason]),
        }
    }
}

/// Fetches the deliberately configured Rust release manifest.
#[must_use]
pub fn check_release(source: Option<&str>, current: &str) -> UpdateStatus {
    let Some(source) = source.filter(|value| !value.trim().is_empty()) else {
        return UpdateStatus::SourceUnconfigured;
    };
    match fetch_release(source, current) {
        Ok(status) => status,
        Err(reason) => UpdateStatus::Unavailable { reason },
    }
}

fn fetch_release(source: &str, current: &str) -> Result<UpdateStatus, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(crate::http_client::tls_config())
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .build()
        .into();
    let body = agent
        .get(source)
        .call()
        .map_err(|error| error.to_string())?
        .body_mut()
        .with_config()
        .limit(16 * 1024)
        .read_to_string()
        .map_err(|error| error.to_string())?;
    let release: serde_json::Value =
        serde_json::from_str(&body).map_err(|error| error.to_string())?;
    if release["project"] != "TrafficMonitor-rs" {
        return Err(crate::localization::text(
            "ui.the_release_source_is_not_the_trafficmonitor_rs_project",
        )
        .into());
    }
    let version = release["version"]
        .as_str()
        .ok_or(crate::localization::text(
            "ui.the_source_has_no_available_release",
        ))?;
    let latest = semver::Version::parse(version).map_err(|error| error.to_string())?;
    let current = semver::Version::parse(current).map_err(|error| error.to_string())?;
    Ok(if latest.cmp_precedence(&current).is_gt() {
        UpdateStatus::NewVersion {
            version: version.into(),
        }
    } else {
        UpdateStatus::Latest
    })
}
