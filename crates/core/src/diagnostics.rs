//! Desktop run records. Key/value fields are one line per event; details are escaped.
#![allow(
    unsafe_code,
    reason = "thread ID query has no pointer or ownership requirements"
)]

mod pipeline;
use pipeline::{RunLayer, Sink};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tracing_subscriber::{Layer, layer::SubscriberExt};

pub const BUILD_ID: &str = env!("TRAFFICMONITOR_BUILD_ID");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warning,
    Error,
}

/// Common fields for desktop, taskbar, network and future service-related events.
/// `windows_error` carries the native Win32 code or HRESULT when available.
#[derive(Clone, Copy)]
pub struct Event<'a> {
    pub level: Level,
    pub module: &'a str,
    pub operation: &'a str,
    pub result: &'a str,
    pub windows_error: Option<i32>,
    pub details: &'a str,
}

/// Maximum size per file and number of desktop log files, including the current file.
#[derive(Clone, Copy)]
pub struct LogLimits {
    pub max_bytes: u64,
    pub max_files: usize,
}
impl Default for LogLimits {
    fn default() -> Self {
        Self {
            max_bytes: 1024 * 1024,
            max_files: 8,
        }
    }
}

pub struct RunLog {
    role: &'static str,
    dispatch: tracing::Dispatch,
    sink: Arc<Mutex<Sink>>,
    path: PathBuf,
    run_id: String,
    settings_path: PathBuf,
    debug_enabled: Arc<AtomicBool>,
    marker_path: PathBuf,
    previous_unfinished_run: Option<String>,
}

impl RunLog {
    /// Starts a separate diagnostic record for one run.
    /// # Errors
    /// Returns an error if the run record cannot be created or written.
    pub fn start(data: &impl AsRef<Path>) -> io::Result<Self> {
        Self::start_with_limits(data, LogLimits::default())
    }

    /// Starts a run with an explicit retention budget. Minimum file size is 4096 bytes.
    /// # Errors
    /// Returns an error for an invalid budget or inaccessible files.
    pub fn start_with_limits(data: &impl AsRef<Path>, limits: LogLimits) -> io::Result<Self> {
        Self::start_at(data.as_ref(), "desktop", limits)
    }

    /// Starts independent machine diagnostics without opening desktop user data.
    /// # Errors
    /// Returns an error if the installation's diagnostic directory is inaccessible.
    pub fn start_service(machine_root: &Path) -> io::Result<Self> {
        fs::create_dir_all(machine_root.join("logs"))?;
        Self::start_at(machine_root, "service", LogLimits::default())
    }

    /// Records an explicit maintenance helper independently of the collector's run marker.
    pub(crate) fn start_maintenance(machine_root: &Path) -> io::Result<Self> {
        Self::start_at(machine_root, "maintenance", LogLimits::default())
    }

    /// Starts the watchdog's independent diagnostic record in the machine directory.
    /// # Errors
    /// Returns the diagnostic initialization failure.
    pub fn start_watchdog(machine_root: &Path) -> io::Result<Self> {
        Self::start_at(machine_root, "service_watchdog", LogLimits::default())
    }

    fn start_at(root: &Path, role: &'static str, limits: LogLimits) -> io::Result<Self> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        if limits.max_bytes < 4096 || limits.max_files == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "log budget must allow at least 4096 bytes and one file",
            ));
        }
        let run_id = format!(
            "{}-{}-{}",
            timestamp_millis(),
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let sink = Sink::open(root, role, &run_id, limits)?;
        let path = sink.path().to_owned();
        let sink = Arc::new(Mutex::new(sink));
        let settings_path = root.join("diagnostics.conf");
        let settings = fs::read_to_string(&settings_path).and_then(|text| match text.trim() {
            "debug=true" => Ok(true),
            "debug=false" => Ok(false),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid diagnostics setting",
            )),
        });
        let marker_path = root.join(format!("last-{role}-run"));
        let previous_unfinished_run = match fs::read_to_string(&marker_path) {
            Ok(marker) => marker
                .strip_prefix("running ")
                .map(|id| id.trim().to_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let debug_enabled = Arc::new(AtomicBool::new(settings.as_ref().copied().unwrap_or(false)));
        let debug_filter = Arc::clone(&debug_enabled);
        let layer = RunLayer {
            sink: Arc::clone(&sink),
            run_id: run_id.clone(),
        }
        .with_filter(tracing_subscriber::filter::dynamic_filter_fn(
            move |metadata, _| {
                *metadata.level() <= tracing::Level::INFO || debug_filter.load(Ordering::Relaxed)
            },
        ));
        let dispatch = tracing::Dispatch::new(tracing_subscriber::registry().with(layer));
        let mut run = Self {
            role,
            dispatch,
            sink,
            path,
            run_id,
            settings_path,
            debug_enabled,
            marker_path,
            previous_unfinished_run,
        };
        run.record(Event {
            level: Level::Info,
            module: role,
            operation: "start",
            result: "ok",
            windows_error: None,
            details: &format!("data_dir={}", root.display()),
        })?;
        fs::write(&run.marker_path, format!("running {}\n", run.run_id))?;
        if let Some(previous) = run.previous_unfinished_run.clone() {
            run.record(Event {
                level: Level::Warning,
                module: role,
                operation: "previous_exit",
                result: "not_recorded",
                windows_error: None,
                details: &format!("previous_run={previous}; 上次未记录正常退出"),
            })?;
        }
        match settings {
            Ok(_) => run.configuration_event("load", "ok", None, "diagnostics setting loaded")?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => run.configuration_event(
                "load",
                "default",
                None,
                "detailed logging disabled by default",
            )?,
            Err(error) => {
                run.configuration_event(
                    "load",
                    "failed",
                    error.raw_os_error(),
                    &error.to_string(),
                )?;
            }
        }
        Ok(run)
    }

    /// Records an orderly shutdown; deliberately never called by `Drop`.
    /// # Errors
    /// Returns an error when the exit record cannot be persisted.
    pub fn normal_exit(&mut self) -> io::Result<()> {
        self.record(Event {
            level: Level::Info,
            module: self.role,
            operation: "normal_exit",
            result: "ok",
            windows_error: None,
            details: "",
        })?;
        // An older concurrently open run must not clear the newest run's marker.
        if fs::read_to_string(&self.marker_path)? == format!("running {}\n", self.run_id) {
            fs::write(&self.marker_path, format!("normal {}\n", self.run_id))?;
        }
        Ok(())
    }

    #[must_use]
    pub fn run_id(&self) -> &str {
        &self.run_id
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn debug_enabled(&self) -> bool {
        self.debug_enabled.load(Ordering::Relaxed)
    }

    /// The last started run without a recorded orderly exit; this does not identify its cause.
    #[must_use]
    pub fn previous_unfinished_run(&self) -> Option<&str> {
        self.previous_unfinished_run.as_deref()
    }

    /// Persists the user's choice and applies it to subsequent events.
    /// # Errors
    /// Returns a filesystem error on save or logging failure; a failed save leaves the choice unchanged.
    pub fn set_debug(&mut self, enabled: bool) -> io::Result<()> {
        if let Err(error) = fs::write(
            &self.settings_path,
            if enabled {
                "debug=true\n"
            } else {
                "debug=false\n"
            },
        ) {
            self.configuration_event("save", "failed", error.raw_os_error(), &error.to_string())?;
            return Err(error);
        }
        self.debug_enabled.store(enabled, Ordering::Relaxed);
        self.configuration_event(
            "save",
            "ok",
            None,
            if enabled { "debug=true" } else { "debug=false" },
        )
    }

    fn configuration_event(
        &mut self,
        operation: &str,
        result: &str,
        windows_error: Option<i32>,
        details: &str,
    ) -> io::Result<()> {
        self.record(Event {
            level: if result == "failed" {
                Level::Error
            } else {
                Level::Info
            },
            module: "configuration",
            operation,
            result,
            windows_error,
            details,
        })
    }

    /// Dispatches, writes and flushes one correlated tracing event synchronously.
    /// No queue or worker can accept and then silently lose a critical event.
    /// `flush` acknowledges an OS write, not power-loss durability (`sync_all`).
    /// # Errors
    /// Returns the actual write, rotation, cleanup or flush error. After an I/O
    /// failure the writer rejects later events because its byte state is uncertain.
    pub fn record(&mut self, event: Event<'_>) -> io::Result<()> {
        let debug_filtered = event.level == Level::Debug && !self.debug_enabled();
        self.sink
            .lock()
            .map_err(|_| io::Error::other("diagnostic sink poisoned"))?
            .receipt = None;
        tracing::dispatcher::with_default(&self.dispatch, || {
            macro_rules! emit {
                ($level:expr) => {
                    tracing::event!(target: "traffic_monitor::diagnostics", $level,
                        module = event.module, operation = event.operation,
                        result = event.result, windows_error = event.windows_error,
                        details = event.details)
                };
            }
            match event.level {
                Level::Debug => emit!(tracing::Level::DEBUG),
                Level::Info => emit!(tracing::Level::INFO),
                Level::Warning => emit!(tracing::Level::WARN),
                Level::Error => emit!(tracing::Level::ERROR),
            }
        });
        let receipt = self
            .sink
            .lock()
            .map_err(|_| io::Error::other("diagnostic sink poisoned"))?
            .receipt
            .take();
        match receipt {
            Some(result) => result,
            None if debug_filtered => Ok(()),
            None => Err(io::Error::other("tracing event had no persistence receipt")),
        }
    }
}

fn token(value: &str) -> String {
    value
        .chars()
        .take(48)
        .map(|character| {
            if character.is_ascii_alphanumeric() || "_.-".contains(character) {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn timestamp_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            static SEQUENCE: AtomicU64 = AtomicU64::new(0);
            Self(std::env::temp_dir().join(format!(
                "tm-tracing-failure-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            )))
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn tracing_write_and_flush_failures_reach_caller_and_keep_running_marker() {
        for step in [pipeline::FailurePoint::Write, pipeline::FailurePoint::Flush] {
            let directory = Directory::new();
            fs::create_dir_all(directory.0.join("logs")).unwrap();
            let data = &directory.0;
            let mut log = RunLog::start(&data).unwrap();
            log.sink.lock().unwrap().fail_at = Some(step);
            let error = log
                .record(Event {
                    level: Level::Error,
                    module: "test",
                    operation: "failure",
                    result: "failed",
                    windows_error: None,
                    details: "critical event",
                })
                .unwrap_err();
            assert_eq!(error.raw_os_error(), Some(112));
            assert!(log.normal_exit().is_err());
            assert_eq!(
                fs::read_to_string(directory.0.join("last-desktop-run")).unwrap(),
                format!("running {}\n", log.run_id())
            );
        }
    }

    #[test]
    fn missing_tracing_receipt_cannot_acknowledge_a_critical_event() {
        let directory = Directory::new();
        fs::create_dir_all(directory.0.join("logs")).unwrap();
        let data = &directory.0;
        let mut log = RunLog::start(&data).unwrap();
        log.dispatch = tracing::Dispatch::none();
        let error = log.normal_exit().unwrap_err();
        assert!(error.to_string().contains("no persistence receipt"));
        assert_eq!(
            fs::read_to_string(directory.0.join("last-desktop-run")).unwrap(),
            format!("running {}\n", log.run_id())
        );
    }

    #[test]
    fn machine_roles_keep_independent_logs_and_exit_markers() {
        let directory = Directory::new();
        let mut service = RunLog::start_service(&directory.0).unwrap();
        let mut watchdog = RunLog::start_watchdog(&directory.0).unwrap();
        let mut maintenance = RunLog::start_maintenance(&directory.0).unwrap();
        for (role, log) in [
            ("service", &mut service),
            ("service_watchdog", &mut watchdog),
            ("maintenance", &mut maintenance),
        ] {
            log.normal_exit().unwrap();
            let text = fs::read_to_string(log.path()).unwrap();
            assert!(text.contains(&format!("module={role} operation=start ")));
            assert!(text.contains(&format!("module={role} operation=normal_exit ")));
            assert_eq!(
                fs::read_to_string(directory.0.join(format!("last-{role}-run"))).unwrap(),
                format!("normal {}\n", log.run_id())
            );
        }
        assert!(!directory.0.join("settings.json").exists());
    }
}
