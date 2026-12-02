//! Service-only last resort when a collector native call or cleanup never returns.
use std::{
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use traffic_monitor_core::diagnostics::{Event, Level, RunLog};

struct Progress {
    armed: AtomicBool,
    tick_ms: AtomicU64,
    origin: Instant,
}
pub(super) struct Watchdog {
    progress: Arc<Progress>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}
impl Watchdog {
    pub(super) fn start(root: &Path, monitored_run: &str) -> io::Result<Self> {
        let mut log = RunLog::start_watchdog(root)?;
        let monitored_run = monitored_run.to_owned();
        let progress = Arc::new(Progress {
            armed: AtomicBool::new(false),
            tick_ms: AtomicU64::new(0),
            origin: Instant::now(),
        });
        let shared = Arc::clone(&progress);
        let (stop, stopped) = mpsc::channel();
        let worker = std::thread::Builder::new().name("collector-watchdog".into()).spawn(move || {
            let _diagnostics = log.enter();
            while matches!(stopped.recv_timeout(Duration::from_millis(250)), Err(mpsc::RecvTimeoutError::Timeout)) {
                let now = u64::try_from(shared.origin.elapsed().as_millis()).unwrap_or(u64::MAX);
                if shared.armed.load(Ordering::Acquire)
                    && now.saturating_sub(shared.tick_ms.load(Ordering::Acquire)) >= 30_000 {
                    let _ = log.record(Event {
                        level: Level::Error, module: "process_monitor", operation: "watchdog",
                        result: "service_loop_stalled", windows_error: None,
                        details: &format!("monitored_run={monitored_run}; no service progress for 30s; terminating own process for SCM recovery"),
                    });
                    // No other process is targeted. SCM's configured delayed failure actions restart us.
                    std::process::abort();
                }
            }
            let _ = log.normal_exit();
        })?;
        Ok(Self {
            progress,
            stop,
            worker: Some(worker),
        })
    }
    pub(super) fn tick(&self, armed: bool) {
        self.progress.tick_ms.store(
            u64::try_from(self.progress.origin.elapsed().as_millis()).unwrap_or(u64::MAX),
            Ordering::Release,
        );
        self.progress.armed.store(armed, Ordering::Release);
    }
}
impl Drop for Watchdog {
    fn drop(&mut self) {
        self.tick(false);
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
