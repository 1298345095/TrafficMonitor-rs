//! Desktop-owned database settings and background updates, separate from per-IP lookup.
use super::IpFamily;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, SystemTime},
};
mod proxy;
mod transport;
mod worker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeoUpdateSettings {
    pub enabled: bool,
    pub update_days: u16,
    pub proxy: String,
}

#[derive(Clone, Debug)]
pub struct GeoSources {
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
}
impl Default for GeoSources {
    fn default() -> Self {
        Self {
            ipv4: [
                "https://cdn.jsdelivr.net/gh/lionsoul2014/ip2region@master/data/ip2region_v4.xdb",
                "https://ip.adysec.com/ip2region/ip2region.xdb",
                "https://fastly.jsdelivr.net/gh/lionsoul2014/ip2region@master/data/ip2region_v4.xdb",
                "https://gcore.jsdelivr.net/gh/lionsoul2014/ip2region@master/data/ip2region_v4.xdb",
                "https://raw.githubusercontent.com/lionsoul2014/ip2region/master/data/ip2region_v4.xdb",
            ].map(str::to_owned).into(),
            ipv6: [
                "https://raw.githubusercontent.com/lionsoul2014/ip2region/master/data/ip2region_v6.xdb",
                "https://cdn.staticaly.com/gh/lionsoul2014/ip2region@master/data/ip2region_v6.xdb",
                "https://fastly.jsdelivr.net/gh/lionsoul2014/ip2region@master/data/ip2region_v6.xdb",
                "https://gcore.jsdelivr.net/gh/lionsoul2014/ip2region@master/data/ip2region_v6.xdb",
            ].map(str::to_owned).into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePhase {
    Idle,
    Checking,
    Downloading,
    Current,
    Updated,
    Failed,
    Disabled,
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{operation}: {message}")]
pub struct UpdateFailure {
    pub operation: &'static str,
    pub windows_error: Option<i32>,
    pub message: String,
}
impl UpdateFailure {
    fn new(operation: &'static str, message: impl Into<String>) -> Self {
        Self {
            operation,
            windows_error: None,
            message: message.into(),
        }
    }
    fn io(operation: &'static str, error: &io::Error) -> Self {
        Self {
            operation,
            windows_error: error.raw_os_error(),
            message: error.to_string(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadAttempt {
    pub source: String,
    pub error: Option<UpdateFailure>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyUpdate {
    pub family: IpFamily,
    pub available: bool,
    pub database_error: Option<UpdateFailure>,
    pub modified: Option<SystemTime>,
    pub phase: UpdatePhase,
    pub source: Option<String>,
    pub attempts: Vec<DownloadAttempt>,
    pub update_error: Option<UpdateFailure>,
}
impl FamilyUpdate {
    fn new(family: IpFamily) -> Self {
        Self {
            family,
            available: false,
            database_error: None,
            modified: None,
            phase: UpdatePhase::Idle,
            source: None,
            attempts: Vec::new(),
            update_error: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeoUpdateStatus {
    pub running: bool,
    pub ipv4: FamilyUpdate,
    pub ipv6: FamilyUpdate,
}
impl GeoUpdateStatus {
    fn family_mut(&mut self, family: IpFamily) -> &mut FamilyUpdate {
        match family {
            IpFamily::V4 => &mut self.ipv4,
            IpFamily::V6 => &mut self.ipv6,
        }
    }
}

impl Default for GeoUpdateStatus {
    fn default() -> Self {
        Self {
            running: false,
            ipv4: FamilyUpdate::new(IpFamily::V4),
            ipv6: FamilyUpdate::new(IpFamily::V6),
        }
    }
}
struct Job {
    generation: u64,
    settings: GeoUpdateSettings,
    now: SystemTime,
    force: bool,
}
struct Reply {
    generation: u64,
    status: GeoUpdateStatus,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum DatabaseStamp {
    Missing,
    Present {
        bytes: u64,
        modified: Option<SystemTime>,
    },
}
impl DatabaseStamp {
    fn read(path: &Path) -> io::Result<Self> {
        match std::fs::metadata(path) {
            Ok(metadata) => Ok(Self::Present {
                bytes: metadata.len(),
                modified: metadata.modified().ok(),
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::Missing),
            Err(error) => Err(error),
        }
    }
}
#[derive(Default)]
struct DatabaseFiles {
    ipv4: Option<DatabaseStamp>,
    ipv6: Option<DatabaseStamp>,
}
impl DatabaseFiles {
    fn slot(&mut self, family: IpFamily) -> &mut Option<DatabaseStamp> {
        match family {
            IpFamily::V4 => &mut self.ipv4,
            IpFamily::V6 => &mut self.ipv6,
        }
    }
}
struct InstallState {
    gate: Mutex<DatabaseFiles>,
    committed: AtomicU64,
    revision: AtomicU64,
}
impl InstallState {
    /// Metadata is read on the updater thread, before entering the installation gate.
    fn observe(&self, family: IpFamily, stamp: DatabaseStamp) {
        let mut files = self
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = files.slot(family);
        if previous.as_ref() != Some(&stamp) {
            self.revision.fetch_add(1, Ordering::Release);
        }
        *previous = Some(stamp);
    }
}
/// One desktop owner drives policy even while the details window is hidden.
pub struct GeoUpdateManager {
    root: PathBuf,
    settings: GeoUpdateSettings,
    epoch: Arc<AtomicU64>,
    active: Arc<AtomicU64>,
    install: Arc<InstallState>,
    observed_install: u64,
    observed_revision: u64,
    requests: SyncSender<Job>,
    replies: Receiver<Reply>,
    checked: Option<SystemTime>,
    status: GeoUpdateStatus,
    stopped: bool,
}
impl GeoUpdateManager {
    /// # Errors
    /// Reports invalid settings or inability to start the sole updater worker.
    pub fn start(root: PathBuf, settings: GeoUpdateSettings) -> io::Result<Self> {
        Self::with_sources(root, settings, GeoSources::default())
    }
    /// Source-list seam for controlled local HTTP/proxy fixtures; production uses the fixed baseline list.
    /// # Errors
    /// Reports invalid settings/source bounds or thread creation errors.
    pub fn with_sources(
        root: PathBuf,
        settings: GeoUpdateSettings,
        sources: GeoSources,
    ) -> io::Result<Self> {
        settings.validate()?;
        if sources.ipv4.len() > 5
            || sources.ipv6.len() > 4
            || sources.ipv4.iter().chain(&sources.ipv6).any(|source| {
                source.len() > 2048
                    || !(source.starts_with("https://") || source.starts_with("http://"))
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid geolocation download sources",
            ));
        }
        let epoch = Arc::new(AtomicU64::new(1));
        let worker_epoch = Arc::clone(&epoch);
        let active = Arc::new(AtomicU64::new(0));
        let worker_active = Arc::clone(&active);
        let install = Arc::new(InstallState {
            gate: Mutex::new(DatabaseFiles::default()),
            committed: AtomicU64::new(0),
            revision: AtomicU64::new(0),
        });
        let worker_install = Arc::clone(&install);
        let worker_root = root.clone();
        let (requests, input) = mpsc::sync_channel::<Job>(1);
        let (output, replies) = mpsc::sync_channel(16);
        std::thread::Builder::new()
            .name("geolocation-updates".into())
            .spawn(move || {
                while let Ok(job) = input.recv() {
                    worker_active.store(job.generation, Ordering::Release);
                    worker::run(
                        &worker_root,
                        &sources,
                        &worker_epoch,
                        &worker_install,
                        &job,
                        &output,
                    );
                    worker_active.store(0, Ordering::Release);
                }
            })?;
        let mut manager = Self {
            root,
            settings,
            epoch,
            active,
            install,
            observed_install: 0,
            observed_revision: 0,
            requests,
            replies,
            checked: None,
            status: GeoUpdateStatus::default(),
            stopped: false,
        };
        if !manager.settings.enabled {
            manager.status.ipv4.phase = UpdatePhase::Disabled;
            manager.status.ipv6.phase = UpdatePhase::Disabled;
        }
        Ok(manager)
    }
    #[must_use]
    pub fn settings(&self) -> &GeoUpdateSettings {
        &self.settings
    }
    #[must_use]
    pub fn status(&self) -> &GeoUpdateStatus {
        &self.status
    }
    /// Changes on initial file observation, installation, or local file replacement/removal.
    /// Progress, failed downloads and settings generations leave lookup caches intact.
    #[must_use]
    pub fn database_revision(&self) -> u64 {
        self.observed_revision
    }
    /// Cancellation is cooperative; this remains true until an old in-flight I/O call returns.
    #[must_use]
    pub fn is_cancelling(&self) -> bool {
        let active = self.active.load(Ordering::Acquire);
        active != 0 && active != self.epoch.load(Ordering::Acquire)
    }
    /// Saves before applying; invalidates in-flight work without joining network I/O.
    /// # Errors
    /// Reports validation/persistence failure, retaining the actual active settings.
    pub fn save_settings(&mut self, settings: GeoUpdateSettings) -> io::Result<()> {
        if self.stopped {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "database updater has stopped",
            ));
        }
        settings.save(&self.root)?;
        if settings == self.settings {
            return Ok(());
        }
        // Serialize only the final replacement with effective settings changes, never network I/O.
        let _install = self
            .install
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.settings = settings;
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.checked = None;
        self.status.running = false;
        let phase = if self.settings.enabled {
            UpdatePhase::Idle
        } else {
            UpdatePhase::Disabled
        };
        self.status.ipv4.phase = phase;
        self.status.ipv6.phase = phase;
        Ok(())
    }
    /// Schedules an asynchronous validity/age check at most once a minute; never opens files.
    pub fn tick(&mut self, now: SystemTime) {
        if self.checked.is_none_or(|previous| {
            now.duration_since(previous)
                .map_or(true, |elapsed| elapsed >= Duration::from_secs(60))
        }) {
            self.enqueue(now, false);
        }
    }
    /// Starts a forced update only when enabled and no current job is outstanding.
    pub fn request_update(&mut self, now: SystemTime) -> bool {
        self.enqueue(now, true)
    }
    fn enqueue(&mut self, now: SystemTime, force: bool) -> bool {
        if self.stopped || !self.settings.enabled || self.status.running {
            return false;
        }
        let job = Job {
            generation: self.epoch.load(Ordering::Acquire),
            settings: self.settings.clone(),
            now,
            force,
        };
        if self.requests.try_send(job).is_err() {
            return false;
        }
        self.checked = Some(now);
        self.status.running = true;
        self.status.ipv4.phase = UpdatePhase::Checking;
        self.status.ipv6.phase = UpdatePhase::Checking;
        true
    }
    /// Consumes committed installs independently of cancellable progress/settings generations.
    /// The database revision also reflects initial observations and external file changes.
    pub fn poll(&mut self) -> bool {
        while let Ok(reply) = self.replies.try_recv() {
            if reply.generation == self.epoch.load(Ordering::Acquire) {
                self.status = reply.status;
            }
        }
        let committed = self.install.committed.load(Ordering::Acquire);
        self.observed_revision = self.install.revision.load(Ordering::Acquire);
        let changed = committed != self.observed_install;
        self.observed_install = committed;
        changed
    }
    /// Ends this application lifetime permanently, preserving next-start preferences on disk.
    pub fn shutdown(&mut self) {
        if !self.stopped {
            let _install = self
                .install
                .gate
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.stopped = true;
            self.epoch.fetch_add(1, Ordering::AcqRel);
            self.status.running = false;
            self.status.ipv4.phase = UpdatePhase::Disabled;
            self.status.ipv6.phase = UpdatePhase::Disabled;
        }
    }
}
impl Drop for GeoUpdateManager {
    fn drop(&mut self) {
        let _install = self
            .install
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.epoch.fetch_add(1, Ordering::Release);
    }
}
impl Default for GeoUpdateSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            update_days: 7,
            proxy: String::new(),
        }
    }
}
impl GeoUpdateSettings {
    /// # Errors
    /// Reports invalid or unreadable settings without replacing them with silent defaults.
    pub fn load(root: &Path) -> io::Result<Self> {
        let value = super::settings::read(root)?;
        let settings = Self {
            enabled: value["enabled"]
                .as_bool()
                .ok_or_else(|| io::Error::other("invalid geolocation switch"))?,
            update_days: match value.get("update_days") {
                None => 7,
                Some(value) => value
                    .as_u64()
                    .and_then(|days| u16::try_from(days).ok())
                    .ok_or_else(|| io::Error::other("invalid update interval"))?,
            },
            proxy: match value.get("proxy") {
                None => String::new(),
                Some(value) => value
                    .as_str()
                    .ok_or_else(|| io::Error::other("invalid proxy setting"))?
                    .into(),
            },
        };
        settings.validate()?;
        Ok(settings)
    }
    /// # Errors
    /// Rejects invalid settings before writing; preserves the existing enabled/unknown fields contract.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        self.validate()?;
        let mut value = super::settings::read(root)?;
        value["enabled"] = self.enabled.into();
        value["update_days"] = self.update_days.into();
        value["proxy"] = self.proxy.clone().into();
        super::settings::write(root, &value)
    }
    pub(crate) fn validate(&self) -> io::Result<()> {
        if !(1..=365).contains(&self.update_days) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "update interval must be 1–365 days",
            ));
        }
        if self.proxy.encode_utf16().count() > 511 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "proxy URI is too long",
            ));
        }
        proxy::configuration(&self.proxy).map(drop)
    }
}
