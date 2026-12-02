//! The application schema and strict budget policy around a synchronous crate writer.
use super::{BUILD_ID, Event, LogLimits, timestamp_millis, token};
use flexi_logger::{
    Cleanup, Criterion, FileSpec, FlexiLoggerError, Naming, WriteMode,
    writers::{ArcFileLogWriter, FileLogWriter, FileLogWriterHandle},
};
use std::{
    collections::BTreeSet,
    fmt::{self, Write as _},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::{
    Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context};
use windows::Win32::System::Threading::GetCurrentThreadId;

pub(super) struct Sink {
    writer: ArcFileLogWriter,
    // Required for the whole dispatch lifetime; dropping the handle shuts the writer down.
    _handle: FileLogWriterHandle,
    path: PathBuf,
    live_path: LiveRunPath,
    role: &'static str,
    limits: LogLimits,
    bytes: u64,
    failed: bool,
    #[cfg(test)]
    pub fail_at: Option<FailurePoint>,
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FailurePoint {
    Write,
    Flush,
}

impl Sink {
    pub fn open(
        root: &Path,
        role: &'static str,
        run_id: &str,
        limits: LogLimits,
    ) -> io::Result<Self> {
        let spec = FileSpec::default()
            .directory(root.join("logs"))
            .basename(format!("{role}-{run_id}"))
            .suppress_timestamp()
            .suffix("log");
        let path = spec.as_pathbuf(Some("rCURRENT"));
        let catalogue_path = fs::canonicalize(root)?
            .join("logs")
            .join(path.file_name().expect("run log has a filename"));
        let live_path = LiveRunPath::reserve(&catalogue_path, role, limits.max_files)?;
        let (writer, handle) = FileLogWriter::builder(spec)
            .write_mode(WriteMode::Direct)
            .cleanup_in_background_thread(false)
            // Automatic rotation consumes some errors and checks the previous size.
            // Only our checked, predictive explicit rotate below may reach the limit.
            .rotate(
                Criterion::Size(u64::MAX),
                Naming::Numbers,
                Cleanup::KeepLogFiles(limits.max_files - 1),
            )
            .try_build_with_handle()
            .map_err(backend_error)?;
        Ok(Self {
            writer,
            _handle: handle,
            path,
            live_path,
            role,
            limits,
            bytes: 0,
            failed: false,
            #[cfg(test)]
            fail_at: None,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write_event(&mut self, line: &str) -> io::Result<()> {
        if self.failed {
            return Err(io::Error::other(
                "diagnostic writer unavailable after a previous I/O failure",
            ));
        }
        let result = self.persist(line);
        // Partial writes/failed rotations have uncertain state. Never acknowledge a
        // later event against a guessed byte count or a potentially lost file.
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn persist(&mut self, line: &str) -> io::Result<()> {
        let length = line.len() as u64;
        if length > self.limits.max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "diagnostic event exceeds file budget",
            ));
        }
        if self.bytes + length > self.limits.max_bytes {
            self.writer.rotate().map_err(backend_error)?;
            self.bytes = 0;
        }
        #[cfg(test)]
        self.inject_failure(FailurePoint::Write)?;
        self.writer.write_all(line.as_bytes())?;
        #[cfg(test)]
        self.inject_failure(FailurePoint::Flush)?;
        self.writer.flush()?;
        self.bytes += length;
        self.retain_files()
    }

    // A real Windows disk-full flush cannot be induced safely/reliably by the
    // fixture. This test-only seam exercises the same synchronous error handling
    // and marker policy for both failing I/O stages without replacing the writer.
    #[cfg(test)]
    fn inject_failure(&self, step: FailurePoint) -> io::Result<()> {
        if self.fail_at == Some(step) {
            Err(io::Error::from_raw_os_error(112))
        } else {
            Ok(())
        }
    }

    // Unique run basenames deliberately isolate simultaneous runs. The backend
    // knows one basename; this catalogue owns the cross-run budget for one role.
    fn retain_files(&self) -> io::Result<()> {
        // Serialize catalogue/prune against starts and other in-process runs.
        let live = LIVE_RUN_PATHS
            .lock()
            .map_err(|_| io::Error::other("live run catalogue poisoned"))?;
        let directory = self.path.parent().expect("run log has a parent directory");
        let mut files = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| owned_log(name, self.role))
            {
                files.push((entry.metadata()?.modified()?, entry.path()));
            }
        }
        files.sort();
        let remove = files.len().saturating_sub(self.limits.max_files);
        let candidates: Vec<_> = files
            .into_iter()
            .filter(|(_, path)| {
                !live.contains(
                    &self
                        .live_path
                        .0
                        .with_file_name(path.file_name().expect("run file has a name")),
                )
            })
            .take(remove)
            .collect();
        if candidates.len() != remove {
            return Err(io::Error::other("role log budget is occupied by live runs"));
        }
        for (_, path) in candidates {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

// This process-local ownership catalogue protects simultaneous RunLogs. It is
// not a cross-process lease: normal application roles have one owner process.
static LIVE_RUN_PATHS: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
struct LiveRunPath(PathBuf);
impl LiveRunPath {
    fn reserve(path: &Path, role: &str, max_files: usize) -> io::Result<Self> {
        let mut live = LIVE_RUN_PATHS
            .lock()
            .map_err(|_| io::Error::other("live run catalogue poisoned"))?;
        let count = live
            .iter()
            .filter(|other| {
                other.parent() == path.parent()
                    && other
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| owned_log(name, role))
            })
            .count();
        if count >= max_files {
            return Err(io::Error::other("role log budget is occupied by live runs"));
        }
        live.insert(path.to_owned());
        Ok(Self(path.to_owned()))
    }
}
impl Drop for LiveRunPath {
    fn drop(&mut self) {
        if let Ok(mut live) = LIVE_RUN_PATHS.lock() {
            live.remove(&self.0);
        }
    }
}

fn backend_error(error: FlexiLoggerError) -> io::Error {
    match error {
        FlexiLoggerError::OutputIo(error) => error,
        error => io::Error::other(error),
    }
}

// Accept the historical <run>[.<segment>].log and the crate's
// <run>_rCURRENT.log / <run>_r<number>.log, never arbitrary role-prefixed files.
fn owned_log(name: &str, role: &str) -> bool {
    let Some(stem) = name
        .strip_prefix(role)
        .and_then(|s| s.strip_prefix('-'))
        .and_then(|s| s.strip_suffix(".log"))
    else {
        return false;
    };
    let run = if let Some((run, suffix)) = stem.split_once("_r") {
        if suffix != "CURRENT" && !digits(suffix) {
            return false;
        }
        run
    } else if let Some((run, segment)) = stem.split_once('.') {
        if !digits(segment) {
            return false;
        }
        run
    } else {
        stem
    };
    let mut parts = run.split('-');
    (0..3).all(|_| parts.next().is_some_and(digits)) && parts.next().is_none()
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) struct RunLayer {
    pub sink: Arc<Mutex<Sink>>,
    pub run_id: String,
}

impl<S: Subscriber> Layer<S> for RunLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _context: Context<'_, S>) {
        let mut fields = Fields {
            module: token(event.metadata().target()),
            operation: "tracing".into(),
            result: "observed".into(),
            ..Fields::default()
        };
        event.record(&mut fields);
        if let Ok(mut sink) = self.sink.lock() {
            // tracing macros cannot return I/O errors. A failed write makes the shared
            // sink reject later records, including the normal-exit acknowledgement.
            let _ = sink.write_event(&fields.line(*event.metadata().level(), &self.run_id));
        }
    }
}

const MAX_DETAILS_CHARS: usize = 256;

#[derive(Default)]
pub(super) struct Fields {
    module: String,
    operation: String,
    result: String,
    details: String,
    windows_error: Option<i64>,
}

impl From<Event<'_>> for Fields {
    fn from(event: Event<'_>) -> Self {
        Self {
            module: token(event.module),
            operation: token(event.operation),
            result: token(event.result),
            details: event.details.into(),
            windows_error: event.windows_error.map(i64::from),
        }
    }
}

impl Fields {
    pub fn line(&self, level: tracing::Level, run_id: &str) -> String {
        // SAFETY: queries only the calling thread's numeric ID.
        let thread_id = unsafe { GetCurrentThreadId() };
        let details: String = self.details.chars().take(MAX_DETAILS_CHARS).collect();
        format!(
            "timestamp_unix_ms={} level={} version={} build={BUILD_ID} run_id={} pid={} tid={thread_id} module={} operation={} event={} result={} windows_error={} details={details:?} truncated={}\n",
            timestamp_millis(),
            level,
            env!("CARGO_PKG_VERSION"),
            run_id,
            std::process::id(),
            self.module,
            self.operation,
            self.operation,
            self.result,
            self.windows_error
                .map_or_else(|| "none".to_owned(), |code| code.to_string()),
            details.len() < self.details.len()
        )
    }
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "module" => self.module = token(value),
            "operation" => self.operation = token(value),
            "result" => self.result = token(value),
            "windows_error" => self.windows_error = value.parse().ok(),
            name => {
                if !self.details.is_empty() {
                    self.details.push_str("; ");
                }
                if name != "message" && name != "details" {
                    let _ = write!(self.details, "{name}=");
                }
                self.details.push_str(value);
            }
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.record_str(field, &format!("{value:?}"));
    }
}
