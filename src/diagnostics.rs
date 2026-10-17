//! Desktop run records. Key/value fields are one line per event; details are escaped.
#![allow(
    unsafe_code,
    reason = "thread ID query has no pointer or ownership requirements"
)]

use crate::user_data::UserData;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::System::Threading::GetCurrentThreadId;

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
    file: Option<File>,
    path: PathBuf,
    run_id: String,
    settings_path: PathBuf,
    debug_enabled: bool,
    limits: LogLimits,
    bytes: u64,
    segment: u64,
    marker_path: PathBuf,
    previous_unfinished_run: Option<String>,
}

impl RunLog {
    /// Starts a separate diagnostic record for one run.
    /// # Errors
    /// Returns an error if the run record cannot be created or written.
    pub fn start(data: &UserData) -> io::Result<Self> {
        Self::start_with_limits(data, LogLimits::default())
    }

    /// Starts a run with an explicit retention budget. Minimum file size is 4096 bytes.
    /// # Errors
    /// Returns an error for an invalid budget or inaccessible files.
    pub fn start_with_limits(data: &UserData, limits: LogLimits) -> io::Result<Self> {
        Self::start_at(data.root(), "desktop", limits)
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

    pub(crate) fn start_watchdog(machine_root: &Path) -> io::Result<Self> {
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
        let path = root.join("logs").join(format!("{role}-{run_id}.log"));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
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
        let mut run = Self {
            role,
            file: Some(file),
            path,
            run_id,
            settings_path,
            debug_enabled: settings.as_ref().copied().unwrap_or(false),
            limits,
            bytes: 0,
            segment: 0,
            marker_path,
            previous_unfinished_run,
        };
        run.retain_files()?;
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
        self.debug_enabled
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
        self.debug_enabled = enabled;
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

    /// Writes and flushes a correlated event. Never supply packet contents or credentials.
    /// # Errors
    /// Returns the filesystem error if the event cannot be persisted.
    pub fn record(&mut self, event: Event<'_>) -> io::Result<()> {
        if event.level == Level::Debug && !self.debug_enabled {
            return Ok(());
        }
        let level = match event.level {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warning => "WARN",
            Level::Error => "ERROR",
        };
        // SAFETY: queries only the calling thread's numeric ID.
        let thread_id = unsafe { GetCurrentThreadId() };
        let details: String = event.details.chars().take(256).collect();
        let line = format!(
            "timestamp_unix_ms={} level={level} version={} build={BUILD_ID} run_id={} pid={} tid={thread_id} module={} operation={} event={} result={} windows_error={} details={:?} truncated={}\n",
            timestamp_millis(),
            env!("CARGO_PKG_VERSION"),
            self.run_id,
            std::process::id(),
            token(event.module),
            token(event.operation),
            token(event.operation),
            token(event.result),
            event
                .windows_error
                .map_or_else(|| "none".to_owned(), |code| code.to_string()),
            details,
            details.len() < event.details.len()
        );
        let length = line.len() as u64;
        if self.bytes + length > self.limits.max_bytes {
            self.rotate()?;
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("log file is unavailable after rotation failure"))?;
        file.write_all(line.as_bytes())?;
        file.flush()?;
        self.bytes += length;
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.take();
        self.segment += 1;
        let archive = self.path.with_file_name(format!(
            "{}-{}.{:06}.log",
            self.role, self.run_id, self.segment
        ));
        if let Err(error) = fs::rename(&self.path, archive) {
            self.file = Some(OpenOptions::new().append(true).open(&self.path)?);
            return Err(error);
        }
        self.file = Some(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&self.path)?,
        );
        self.bytes = 0;
        self.retain_files()
    }

    fn retain_files(&self) -> io::Result<()> {
        let directory = self.path.parent().expect("run log has a parent directory");
        let mut files = fs::read_dir(directory)?
            .filter_map(Result::ok)
            .filter(|entry| {
                entry.file_name().to_str().is_some_and(|name| {
                    name.starts_with(&format!("{}-", self.role))
                        && Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
                })
            })
            .map(|entry| Ok((entry.metadata()?.modified()?, entry.path())))
            .collect::<io::Result<Vec<_>>>()?;
        files.sort();
        let remove = files.len().saturating_sub(self.limits.max_files);
        for (_, path) in files
            .into_iter()
            .filter(|(_, path)| path != &self.path)
            .take(remove)
        {
            fs::remove_file(path)?;
        }
        Ok(())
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
