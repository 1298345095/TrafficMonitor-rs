//! Routes the process logging facade into the current run's synchronous file writer.
use super::{Event, Level, Sink, pipeline::Fields};
use std::{
    cell::RefCell,
    io,
    marker::PhantomData,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

thread_local! {
    static CURRENT: RefCell<Option<LogContext>> = const { RefCell::new(None) };
}

/// A run's logging destination and live filter, explicitly transferable to worker threads.
#[derive(Clone)]
pub struct LogContext {
    pub(super) sink: Arc<Mutex<Sink>>,
    pub(super) run_id: Arc<str>,
    pub(super) debug_enabled: Arc<AtomicBool>,
}

impl LogContext {
    /// Captures this thread's current destination; unscoped threads have none.
    #[must_use]
    pub fn current() -> Option<Self> {
        CURRENT
            .try_with(|current| current.borrow().clone())
            .ok()
            .flatten()
    }

    /// Routes this thread's records here until the returned guard drops.
    pub fn enter(&self) -> LogScope {
        LogScope {
            previous: CURRENT.replace(Some(self.clone())),
            _thread: PhantomData,
        }
    }

    fn enabled(&self, level: log::Level) -> bool {
        level <= log::Level::Info || self.debug_enabled.load(Ordering::Relaxed)
    }

    pub(super) fn record(&self, event: Event<'_>) -> io::Result<()> {
        let level = match event.level {
            Level::Debug => log::Level::Debug,
            Level::Info => log::Level::Info,
            Level::Warning => log::Level::Warn,
            Level::Error => log::Level::Error,
        };
        self.write(&Fields::from(event), level)
    }

    fn write(&self, fields: &Fields, level: log::Level) -> io::Result<()> {
        if !self.enabled(level) {
            return Ok(());
        }
        let line = fields.line(level, &self.run_id);
        self.sink
            .lock()
            .map_err(|_| io::Error::other("diagnostic sink poisoned"))?
            .write_event(&line)
    }
}

/// Restores the previous run on the creating thread, including during unwinding.
#[must_use = "keep the guard alive for the logging scope"]
pub struct LogScope {
    previous: Option<LogContext>,
    _thread: PhantomData<Rc<()>>,
}
impl Drop for LogScope {
    fn drop(&mut self) {
        drop(CURRENT.replace(self.previous.take()));
    }
}

struct Router;
impl log::Log for Router {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        LogContext::current().is_some_and(|context| context.enabled(metadata.level()))
    }

    fn log(&self, record: &log::Record<'_>) {
        if let Some(context) = LogContext::current()
            && context.enabled(record.level())
        {
            // Log macros cannot return I/O errors. Sink latches any write failure so that
            // subsequent critical records and normal_exit cannot acknowledge success.
            let _ = context.write(&Fields::from_record(record), record.level());
        }
    }

    // Every event is already flushed synchronously by Sink.
    fn flush(&self) {}
}

pub(super) fn initialize() -> io::Result<()> {
    static INITIALIZED: OnceLock<Result<(), log::SetLoggerError>> = OnceLock::new();
    let initialized = INITIALIZED.get_or_init(|| {
        log::set_logger(&Router)?;
        // Each context applies its own dynamic filter; one run never silences another.
        log::set_max_level(log::LevelFilter::Trace);
        Ok(())
    });
    initialized
        .as_ref()
        .map_err(|error| io::Error::new(io::ErrorKind::AlreadyExists, error.to_string()))
        .copied()
}
