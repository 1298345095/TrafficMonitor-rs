use super::{BaseMonitor, BaseSnapshot, NetworkSelection, Reading, SystemCounters};
use std::{
    io,
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

enum Command {
    Select(NetworkSelection),
    RefreshInterval(Duration),
    Reset,
}

/// A single-slot snapshot mailbox. Windows queries never run while holding its lock.
pub struct MonitorWorker {
    commands: Sender<Command>,
    latest: Arc<Mutex<Option<(Instant, BaseSnapshot)>>>,
}

impl MonitorWorker {
    /// # Errors
    /// Returns the OS error if the sampling thread cannot be started.
    pub fn start() -> io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let output = Arc::clone(&latest);
        thread::Builder::new()
            .name("base-monitor".into())
            .spawn(move || {
                let mut source = SystemCounters::new();
                let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
                let mut refresh_interval = Duration::from_secs(1);
                loop {
                    let snapshot = monitor.observe(source.sample());
                    if let Ok(mut slot) = output.lock() {
                        *slot = Some((Instant::now(), snapshot));
                    }
                    match receiver.recv_timeout(refresh_interval) {
                        Ok(Command::Select(selection)) => monitor.select(selection),
                        Ok(Command::RefreshInterval(interval)) => refresh_interval = interval,
                        Ok(Command::Reset) => monitor.reset(),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })?;
        Ok(Self { commands, latest })
    }

    pub fn select(&self, selection: NetworkSelection) {
        let _ = self.commands.send(Command::Select(selection));
    }
    pub fn reset(&self) {
        let _ = self.commands.send(Command::Reset);
    }

    /// Change the actual sampler cadence. Display settings validate 250–3000 ms.
    /// # Errors
    /// Rejects intervals outside the supported range without altering collection.
    pub fn set_refresh_interval(&self, interval: Duration) -> Result<(), String> {
        if !(Duration::from_millis(250)..=Duration::from_millis(3000)).contains(&interval) {
            return Err("刷新间隔必须为 250–3000 毫秒。".into());
        }
        self.commands
            .send(Command::RefreshInterval(interval))
            .map_err(|_| "基础采样线程已停止。".into())
    }

    /// A busy mailbox never stalls the UI; old data is explicitly unavailable.
    #[must_use]
    pub fn snapshot(&self) -> Option<BaseSnapshot> {
        let slot = self.latest.try_lock().ok()?;
        let (at, snapshot) = slot.as_ref()?;
        let mut snapshot = snapshot.clone();
        if at.elapsed() > Duration::from_secs(5) {
            snapshot.network = Reading::Unavailable("采样已中断".into());
            snapshot.cpu_percent = Reading::Unavailable("采样已中断".into());
            snapshot.memory = super::MemoryReading::Unavailable { error_code: 1460 };
        }
        Some(snapshot)
    }
}
