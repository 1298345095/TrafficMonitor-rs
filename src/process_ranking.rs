//! Recent process ordering shared by taskbar rows and the Top 5 window.
use crate::process_monitor::{
    CaptureState, Direction, MAX_PROCESSES, ProcessIdentity, ProcessSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Independent preferences also provide stable fields for legacy settings import.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingColorMode {
    #[default]
    System,
    Dark,
    Light,
}
impl RankingColorMode {
    /// Resolve the shared process-details/ranking preference. Forced modes never
    /// consult the system; an unavailable app-theme preference falls back to light.
    #[must_use]
    pub fn is_dark(self) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::System => system_app_dark(),
        }
    }
}
#[allow(unsafe_code, reason = "read-only current-user app-theme DWORD query")]
fn system_app_dark() -> bool {
    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        core::w,
    };
    let mut light = 1_u32;
    let mut size = 4_u32;
    // SAFETY: static names and initialized DWORD output of the exact declared size.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&raw mut size),
        )
        .is_ok()
            && light == 0
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent persisted user choices mirror separate native controls"
)]
pub struct ProcessRankingSettings {
    pub version: u32,
    pub show_process_name: bool,
    #[serde(default)]
    pub transparent_area: bool,
    #[serde(default = "default_area_width")]
    pub transparent_width: u16,
    #[serde(default = "default_true")]
    pub popup_enabled: bool,
    #[serde(default = "default_true")]
    pub native_tooltip_enabled: bool,
    #[serde(default = "default_true")]
    pub taskbar_tooltip_enabled: bool,
    #[serde(default = "default_true")]
    pub floating_tooltip_enabled: bool,
    #[serde(default)]
    /// One saved theme for both process details and ranking (legacy name retained on disk).
    pub color_mode: RankingColorMode,
}
const fn default_area_width() -> u16 {
    100
}
const fn default_true() -> bool {
    true
}
impl Default for ProcessRankingSettings {
    fn default() -> Self {
        Self {
            version: 1,
            show_process_name: true,
            transparent_area: false,
            transparent_width: default_area_width(),
            popup_enabled: true,
            native_tooltip_enabled: true,
            taskbar_tooltip_enabled: true,
            floating_tooltip_enabled: true,
            color_mode: RankingColorMode::System,
        }
    }
}
impl ProcessRankingSettings {
    fn validate(&self) -> io::Result<()> {
        if self.version != 1 || self.transparent_width > 500 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                crate::localization::text(
                    "ui.invalid_process_ranking_settings_version_or_transparent_area_width",
                ),
            ));
        }
        Ok(())
    }
    /// Convert the pinned plugin's known options. Ticket 20 owns authorization,
    /// retaining unknown fields, and durable import; this method performs no I/O.
    /// # Errors
    /// Rejects malformed types and values outside the pinned source's supported range.
    pub fn with_legacy_options(&self, bytes: &[u8]) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct Legacy {
            transparent_width: Option<u16>,
            popup_enabled: Option<bool>,
            show_speed_items: Option<bool>,
            color_mode: Option<u8>,
        }
        let legacy: Legacy = serde_json::from_slice(bytes)?;
        let mut value = self.clone();
        if let Some(width) = legacy.transparent_width {
            value.transparent_width = width;
        }
        if let Some(enabled) = legacy.popup_enabled {
            value.popup_enabled = enabled;
        }
        if let Some(enabled) = legacy.show_speed_items {
            value.native_tooltip_enabled = enabled;
        }
        if let Some(mode) = legacy.color_mode {
            value.color_mode = match mode {
                0 => RankingColorMode::System,
                1 => RankingColorMode::Dark,
                2 => RankingColorMode::Light,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        crate::localization::text("ui.invalid_process_ranking_color_mode"),
                    ));
                }
            };
        }
        value.validate()?;
        Ok(value)
    }
    /// # Errors
    /// Reports malformed/unsupported preferences and filesystem failures.
    pub fn load(root: &Path) -> io::Result<Self> {
        let bytes = match fs::read(root.join("process-ranking-settings.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let value: Self = serde_json::from_slice(&bytes)?;
        value.validate()?;
        Ok(value)
    }
    /// # Errors
    /// Reports the actual write/replace failure, preserving the previous file.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        self.validate()?;
        let path = root.join("process-ranking-settings.json");
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() && created {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

/// Rates belong to the current valid interval; smoothing affects ordering only.
#[derive(Clone, Debug)]
pub struct RankedProcess {
    pub identity: ProcessIdentity,
    pub upload_bytes_per_second: f64,
    pub download_bytes_per_second: f64,
    ema_upload: f64,
    ema_download: f64,
    idle_rounds: u32,
}
impl RankedProcess {
    #[must_use]
    pub const fn rate(&self, direction: Direction) -> f64 {
        match direction {
            Direction::Upload => self.upload_bytes_per_second,
            Direction::Download => self.download_bytes_per_second,
        }
    }
    fn score(&self, direction: Direction) -> f64 {
        let rate = self.rate(direction);
        if rate > 0.01 {
            rate
        } else {
            0.5 * match direction {
                Direction::Upload => self.ema_upload,
                Direction::Download => self.ema_download,
            }
        }
    }
}

#[derive(Clone)]
pub struct ProcessRanking {
    rows: Arc<BTreeMap<(u32, Option<u64>), RankedProcess>>,
    last: Option<(u64, u64)>,
    state: CaptureState,
}
impl Default for ProcessRanking {
    fn default() -> Self {
        Self {
            rows: Arc::new(BTreeMap::new()),
            last: None,
            state: CaptureState::Idle,
        }
    }
}
impl ProcessRanking {
    /// Consume each service interval once. Unavailable intervals freeze recent history
    /// but never expose its rates as live data. Partial intervals show only current
    /// attributed observations; they never turn retained rows into measured zeroes.
    /// A new session starts fresh history.
    pub fn observe(&mut self, snapshot: Option<&ProcessSnapshot>) {
        let Some(snapshot) = snapshot else {
            self.state = CaptureState::Failed;
            return;
        };
        if !snapshot.state.has_ranking_rates() || snapshot.interval_ns == 0 {
            self.state = if snapshot.state.has_ranking_rates() {
                CaptureState::Interrupted
            } else {
                snapshot.state
            };
            return;
        }
        if self
            .last
            .is_some_and(|(session, _)| session != snapshot.session_id)
        {
            self.rows = Arc::new(BTreeMap::new());
            self.last = None;
        }
        if self
            .last
            .is_some_and(|(_, sequence)| sequence >= snapshot.sequence)
        {
            return;
        }
        self.state = snapshot.state;
        self.last = Some((snapshot.session_id, snapshot.sequence));
        let rows = Arc::make_mut(&mut self.rows);
        // A PID without its creation time is only a current-interval observation.
        // It cannot prove the same lifetime in the next interval, even if the name matches.
        rows.retain(|&(_, birth), _| birth.is_some());
        for row in rows.values_mut() {
            row.idle_rounds += 1;
            row.upload_bytes_per_second = 0.0;
            row.download_bytes_per_second = 0.0;
        }
        for process in &snapshot.processes {
            let identity = &process.identity;
            rows.retain(|&(pid, birth), _| {
                pid != identity.pid || birth == identity.started_at_100ns
            });
            let row = rows
                .entry((identity.pid, identity.started_at_100ns))
                .or_insert_with(|| RankedProcess {
                    identity: identity.clone(),
                    upload_bytes_per_second: 0.0,
                    download_bytes_per_second: 0.0,
                    ema_upload: 0.0,
                    ema_download: 0.0,
                    idle_rounds: 0,
                });
            let upload = process
                .upload_bytes_per_second(snapshot.interval_ns)
                .unwrap_or(0.0);
            let download = process
                .download_bytes_per_second(snapshot.interval_ns)
                .unwrap_or(0.0);
            if row.idle_rounds == 0 || row.ema_upload == 0.0 {
                row.ema_upload = upload;
                row.ema_download = download;
            } else {
                row.ema_upload = 0.3 * upload + 0.7 * row.ema_upload;
                row.ema_download = 0.3 * download + 0.7 * row.ema_download;
            }
            row.identity = identity.clone();
            row.upload_bytes_per_second = upload;
            row.download_bytes_per_second = download;
            row.idle_rounds = 0;
        }
        rows.retain(|_, row| row.idle_rounds <= 30);
        for row in rows.values_mut().filter(|row| row.idle_rounds > 0) {
            row.ema_upload *= 0.7;
            row.ema_download *= 0.7;
        }
        while rows.len() > MAX_PROCESSES {
            let oldest = rows
                .iter()
                .max_by_key(|(_, row)| row.idle_rounds)
                .map(|(key, _)| *key);
            if let Some(key) = oldest {
                rows.remove(&key);
            }
        }
    }
    #[must_use]
    pub const fn state(&self) -> CaptureState {
        self.state
    }
    #[must_use]
    pub fn top(&self, direction: Direction) -> Vec<RankedProcess> {
        if !self.state.has_ranking_rates() {
            return Vec::new();
        }
        let mut rows: Vec<_> = self
            .rows
            .values()
            .filter(|row| self.state != CaptureState::Partial || row.idle_rounds == 0)
            .collect();
        rows.sort_by(|a, b| {
            b.score(direction)
                .total_cmp(&a.score(direction))
                .then_with(|| a.identity.cmp(&b.identity))
        });
        rows.into_iter().take(5).cloned().collect()
    }
}
