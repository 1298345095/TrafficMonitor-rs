//! Process-owned panic/exception artifacts. Install once, before starting application work.
//! A dedicated thread serializes `DbgHelp`; the faulting thread waits at most ten seconds.
#![allow(
    unsafe_code,
    reason = "Win32 dump worker and audited single-slot callback handoff"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::UnsafeCell,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    System::{
        Diagnostics::Debug::{
            CONTEXT, CONTEXT_AMD64, CONTEXT_XSTATE_AMD64, EXCEPTION_POINTERS, EXCEPTION_RECORD,
            MINIDUMP_EXCEPTION_INFORMATION, MiniDumpNormal, MiniDumpWriteDump,
            SetUnhandledExceptionFilter,
        },
        Threading::{
            CreateEventW, GetCurrentProcess, GetCurrentThreadId, SetEvent, WaitForSingleObject,
        },
    },
};

const IDLE: u32 = 0;
const WRITING: u32 = 1;
const READY: u32 = 2;
const DONE: u32 = 3;
const WAIT_MS: u32 = 10_000;
static RUNTIME: OnceLock<Arc<Shared>> = OnceLock::new();

/// Desktop supplies its user log directory; service supplies its configured machine directory.
pub struct CrashConfig {
    pub directory: PathBuf,
    pub role: String,
    pub run_id: String,
    pub log_path: PathBuf,
    pub max_events: usize,
}

impl CrashConfig {
    #[must_use]
    pub fn new(directory: PathBuf, role: &str, run_id: &str, log_path: PathBuf) -> Self {
        Self {
            directory,
            role: role.into(),
            run_id: run_id.into(),
            log_path,
            max_events: 16,
        }
    }
}

struct KernelEvent(HANDLE);
// SAFETY: Windows event handles support concurrent wait/signal from different threads.
// Shared owns both handles for the entire process handler lifetime.
unsafe impl Send for KernelEvent {}
// SAFETY: wait/signal do not mutate Rust memory behind the handle.
unsafe impl Sync for KernelEvent {}
impl Drop for KernelEvent {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns a handle returned by CreateEventW.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Request {
    native: bool,
    exception: EXCEPTION_RECORD,
    context: CONTEXT,
    tid: u32,
    message: [u8; 1024],
    location: [u8; 512],
    line: u32,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            native: false,
            exception: EXCEPTION_RECORD::default(),
            context: CONTEXT::default(),
            tid: 0,
            message: [0; 1024],
            location: [0; 512],
            line: 0,
        }
    }
}

struct Shared {
    config: CrashConfig,
    executable: PathBuf,
    state: AtomicU32,
    sequence: AtomicU64,
    skipped: AtomicU64,
    request: UnsafeCell<Request>,
    wake: KernelEvent,
    done: KernelEvent,
}
// SAFETY: the producer exclusively owns request after IDLE->WRITING. READY release
// publishes to the sole worker (acquire). The producer never accesses it again until
// DONE acquire, then releases IDLE. On timeout it never releases ownership or reuses
// the slot. Only immutable metadata and atomic counters are otherwise shared.
unsafe impl Sync for Shared {}
// SAFETY: Shared is moved only behind Arc. Native records own a copied CONTEXT;
// ExceptionRecord is cleared and ExceptionAddress is an opaque numeric address.
// The same atomic ownership protocol protects all pointer-containing fields.
unsafe impl Send for Shared {}

/// Installs process-wide handlers and a ready dump worker. Successful installation lasts
/// until process exit and must not be repeated or replaced by another component.
/// # Errors
/// Returns directory, event, thread or duplicate-install errors before registering hooks.
pub fn install(config: CrashConfig) -> io::Result<()> {
    if config.max_events == 0 || !valid_token(&config.role) || !valid_token(&config.run_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid crash role, run ID or retention",
        ));
    }
    if RUNTIME.get().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "crash handlers already installed",
        ));
    }
    fs::create_dir_all(&config.directory)?;
    fs::create_dir_all(config.directory.join("dumps"))?;
    maintain(&config)?;
    let shared = Arc::new(Shared {
        config,
        executable: std::env::current_exe()?,
        state: AtomicU32::new(IDLE),
        sequence: AtomicU64::new(0),
        skipped: AtomicU64::new(0),
        request: UnsafeCell::new(Request::default()),
        // SAFETY: unnamed auto-reset events, no borrowed security descriptor or name.
        wake: KernelEvent(
            unsafe { CreateEventW(None, false, false, None) }.map_err(io::Error::other)?,
        ),
        // SAFETY: same as wake; owns a separate completion event.
        done: KernelEvent(
            unsafe { CreateEventW(None, false, false, None) }.map_err(io::Error::other)?,
        ),
    });
    let worker = Arc::clone(&shared);
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(0);
    std::thread::Builder::new()
        .name("crash-artifacts".into())
        .spawn(move || {
            if ready_tx.send(()).is_ok() {
                worker_loop(&worker);
            }
        })?;
    ready_rx.recv().map_err(io::Error::other)?;
    RUNTIME.set(shared).map_err(|_| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "crash handlers already installed",
        )
    })?;
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(shared) = RUNTIME.get() {
            if shared.claim() {
                // SAFETY: claim acquired the unique producer slot; worker is asleep.
                let request = unsafe { &mut *shared.request.get() };
                request.native = false;
                request.location.fill(0);
                request.line = 0;
                // SAFETY: obtains only the caller's numeric thread ID.
                request.tid = unsafe { GetCurrentThreadId() };
                let message = info
                    .payload()
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("non-string panic payload");
                copy_text(&mut request.message, message);
                if let Some(location) = info.location() {
                    copy_text(&mut request.location, location.file());
                    request.line = location.line();
                }
                shared.submit();
            }
        }
        previous(info);
    }));
    // SAFETY: callback has the required system ABI, process-lived state, and never unwinds.
    // This application owns the top-level filter; no plugin may replace it.
    unsafe {
        SetUnhandledExceptionFilter(Some(native_exception));
    }
    Ok(())
}

unsafe extern "system" fn native_exception(pointers: *const EXCEPTION_POINTERS) -> i32 {
    // Only the OS-supplied, currently live exception pointers are read here. No allocations,
    // formatting, logging, locks, dynamic callbacks or panicking operations occur in this ABI.
    if let Some(shared) = RUNTIME.get() {
        if !pointers.is_null() && shared.claim() {
            // SAFETY: Windows invokes this filter with a valid EXCEPTION_POINTERS.
            let pointers = unsafe { &*pointers };
            if !pointers.ExceptionRecord.is_null() && !pointers.ContextRecord.is_null() {
                // SAFETY: claim exclusively owns the aligned slot, and Windows supplies live,
                // initialized records for the entire filter invocation. Copy before publication;
                // nested record pointers are deliberately not retained.
                unsafe {
                    let request = &mut *shared.request.get();
                    request.native = true;
                    request.tid = GetCurrentThreadId();
                    request.exception = *pointers.ExceptionRecord;
                    request.exception.ExceptionRecord = std::ptr::null_mut();
                    request.context = *pointers.ContextRecord;
                    // Only the fixed CONTEXT is owned here. XSTATE needs a larger buffer
                    // initialized by InitializeContext; never advertise uncopied extension
                    // data beyond this allocation. Preserve the AMD64 architecture flag.
                    request.context.ContextFlags.0 &= !(CONTEXT_XSTATE_AMD64.0 & !CONTEXT_AMD64.0);
                }
                shared.submit();
            } else {
                shared.state.store(IDLE, Ordering::Release);
            }
        }
    }
    // EXCEPTION_EXECUTE_HANDLER: terminate after the attempt, never resume the fault.
    1
}

fn valid_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 160
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn copy_text<const N: usize>(target: &mut [u8; N], source: &str) {
    target.fill(0);
    for (dest, byte) in target
        .iter_mut()
        .take(N.saturating_sub(1))
        .zip(source.bytes())
    {
        *dest = byte;
    }
}
fn text(value: &[u8]) -> String {
    String::from_utf8_lossy(value.split(|b| *b == 0).next().unwrap_or_default()).into_owned()
}
impl Shared {
    fn claim(&self) -> bool {
        if self
            .state
            .compare_exchange(IDLE, WRITING, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            true
        } else {
            self.skipped.fetch_add(1, Ordering::Relaxed);
            false
        }
    }
    fn submit(&self) {
        self.state.store(READY, Ordering::Release);
        // SAFETY: process-lived kernel events; wait is bounded and no OS pointers are queued.
        unsafe {
            if SetEvent(self.wake.0).is_ok()
                && WaitForSingleObject(self.done.0, WAIT_MS) == WAIT_OBJECT_0
                && self.state.load(Ordering::Acquire) == DONE
            {
                self.state.store(IDLE, Ordering::Release);
            }
        }
        // On failure/timeout leave the slot owned forever, even if the worker later finishes.
        // A later panic cannot overwrite data still consumed by MiniDumpWriteDump.
    }
}

fn worker_loop(shared: &Shared) {
    loop {
        // SAFETY: event is held for the worker's lifetime; no Rust locks are held while waiting.
        if unsafe { WaitForSingleObject(shared.wake.0, u32::MAX) } != WAIT_OBJECT_0 {
            return;
        }
        if shared.state.load(Ordering::Acquire) != READY {
            continue;
        }
        // SAFETY: READY transfers exclusive request access to this sole worker until DONE.
        let request = unsafe { &mut *shared.request.get() };
        let _ = write_artifact(shared, request);
        shared.state.store(DONE, Ordering::Release);
        // SAFETY: signals the corresponding waiting producer after all request reads finish.
        let _ = unsafe { SetEvent(shared.done.0) };
    }
}

#[allow(
    clippy::unnecessary_debug_formatting,
    reason = "manifest paths must be quoted and escaped to remain one field per line"
)]
fn write_artifact(shared: &Shared, request: &mut Request) -> io::Result<()> {
    let config = &shared.config;
    let (event_id, directory) = loop {
        let sequence = shared.sequence.fetch_add(1, Ordering::Relaxed);
        let event_id = format!(
            "{}-{}-{}-{sequence:06}",
            config.role,
            config.run_id,
            std::process::id()
        );
        let directory = config.directory.join(&event_id);
        match fs::create_dir(&directory) {
            Ok(()) => break (event_id, directory),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error),
        }
    };
    let dump_path = config
        .directory
        .join("dumps")
        .join(format!("{event_id}.dmp"));
    // This is an emergency artifact manifest, independent of the normal tracing
    // dispatch: the faulting/panicking thread may own its sink lock or have
    // poisoned it. The prestarted dump worker must not wait for that lock, and
    // must persist the actual dump result even when ordinary diagnostics failed.
    // Exclusive open also prevents retention from removing an in-progress record.
    let mut record = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(directory.join("event.txt"))?;
    let kind = if request.native {
        "native_exception"
    } else {
        "rust_panic"
    };
    writeln!(
        record,
        "schema=1\nevent_id={event_id}\nkind={kind}\ntimestamp_unix_ms={}\nrole={}\nrun_id={}\nbuild_id={}\nversion={}\npid={}\ntid={}\nexecutable={:?}\nlog_path={:?}\ndump_path={:?}\ndump_flags=MiniDumpNormal\nskipped_busy={}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        config.role,
        config.run_id,
        crate::diagnostics::BUILD_ID,
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        request.tid,
        shared.executable,
        config.log_path,
        dump_path,
        shared.skipped.load(Ordering::Relaxed)
    )?;
    if request.native {
        writeln!(
            record,
            "dump_context=faulting_thread\nexception_code={:#010x}\nexception_address={:p}\nlinked_exception_records=omitted",
            request.exception.ExceptionCode.0, request.exception.ExceptionAddress
        )?;
    } else {
        writeln!(
            record,
            "dump_context=process_snapshot_not_panic_stack\npanic_message={:?}\npanic_file={:?}\npanic_line={}",
            text(&request.message),
            text(&request.location),
            request.line
        )?;
    }
    writeln!(record, "dump_status=attempting")?;
    record.sync_all()?;
    let outcome = write_dump(&dump_path, request);
    match outcome {
        Ok(()) => writeln!(record, "dump_status=written")?,
        Err((stage, error)) => writeln!(
            record,
            "dump_status=failed\nfailure_stage={stage}\nfailure={error}"
        )?,
    }
    writeln!(
        record,
        "skipped_busy_total_at_completion={}",
        shared.skipped.load(Ordering::Relaxed)
    )?;
    record.sync_all()?;
    drop(record);
    maintain(config)
}

// Runs only on healthy startup or the dedicated worker, never in the native callback.
// An exclusive manifest handle excludes live writers. Remove only recognized files;
// never recursively delete a directory or follow directory symlinks.
fn maintain(config: &CrashConfig) -> io::Result<()> {
    let mut events = Vec::new();
    for entry in fs::read_dir(&config.directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&format!("{}-", config.role)) {
            continue;
        }
        let path = entry.path().join("event.txt");
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .append(true)
            .share_mode(0)
            .open(&path)
        else {
            continue;
        };
        let mut record = String::new();
        file.read_to_string(&mut record)?;
        if !record.starts_with(&format!("schema=1\nevent_id={name}\n")) {
            continue;
        }
        let status = record
            .lines()
            .filter_map(|line| line.strip_prefix("dump_status="))
            .next_back();
        if status == Some("attempting") {
            writeln!(
                file,
                "dump_status=incomplete\nfailure_stage=previous_attempt_not_completed"
            )?;
            file.sync_all()?;
        } else if status == Some("written")
            && !config
                .directory
                .join("dumps")
                .join(format!("{name}.dmp"))
                .is_file()
        {
            writeln!(
                file,
                "dump_status=missing\nfailure_stage=previous_dump_no_longer_present"
            )?;
            file.sync_all()?;
        }
        events.push((entry.metadata()?.created()?, name, entry.path()));
    }
    events.sort();
    let remove_count = events.len().saturating_sub(config.max_events);
    for (_, name, directory) in events.into_iter().take(remove_count) {
        let dump = config.directory.join("dumps").join(format!("{name}.dmp"));
        match fs::remove_file(dump) {
            Ok(()) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
        fs::remove_file(directory.join("event.txt"))?;
        fs::remove_dir(directory)?;
    }
    Ok(())
}

fn write_dump(path: &std::path::Path, request: &mut Request) -> Result<(), (&'static str, String)> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            (
                "create",
                format!("os_error={:?} message={error}", error.raw_os_error()),
            )
        })?;
    let mut pointers = EXCEPTION_POINTERS {
        ExceptionRecord: &raw mut request.exception,
        ContextRecord: &raw mut request.context,
    };
    let exception = MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: request.tid,
        ExceptionPointers: &raw mut pointers,
        ClientPointers: false.into(),
    };
    // SAFETY: current process and PID match, File owns the writable handle throughout
    // the synchronous call. The copied context and record remain exclusively owned in the
    // slot even if the callback times out. Local pointers live through this call. Packed
    // exception info is passed as a whole; no references to its unaligned fields are formed.
    // No callbacks; sole worker serializes DbgHelp.
    unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            std::process::id(),
            HANDLE(file.as_raw_handle()),
            MiniDumpNormal,
            request.native.then_some(&raw const exception),
            None,
            None,
        )
    }
    .map_err(|error| {
        (
            "MiniDumpWriteDump",
            format!("hresult={} hex={:#010x}", error.code().0, error.code().0),
        )
    })?;
    file.sync_all().map_err(|error| {
        (
            "flush",
            format!("os_error={:?} message={error}", error.raw_os_error()),
        )
    })
}
