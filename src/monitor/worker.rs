use super::{BaseMonitor, BaseSnapshot, NetworkSelection, Reading, SystemCounters};
use crate::history::{
    DailyTraffic, HistoryRecorder, LegacyHistoryImport, LegacyImportResult, LocalDate,
};
use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

enum Command {
    Select(NetworkSelection),
    CpuUsage(super::CpuUsageMethod),
    RefreshInterval(Duration),
    Reset,
    Import(LegacyHistoryImport),
    Stop,
}

#[derive(Clone, Debug)]
pub struct HistorySnapshot {
    pub rows: Vec<DailyTraffic>,
    pub status: String,
    pub error: Option<String>,
}
impl HistorySnapshot {
    /// Ready empty days are zero; failed history reads/writes remain unavailable.
    #[must_use]
    pub fn today_bytes(&self, date: LocalDate) -> Option<u64> {
        self.error.is_none().then(|| {
            self.rows
                .iter()
                .find(|row| row.date == date)
                .map_or(0, DailyTraffic::total_bytes)
        })
    }
}

pub struct HistoryEvent {
    pub operation: &'static str,
    pub error: Option<String>,
    /// Native filesystem error; format and validation failures have no Windows code.
    pub windows_error: Option<i32>,
    pub details: String,
}

/// A single-slot snapshot mailbox. Windows queries never run while holding its lock.
pub struct MonitorWorker {
    disk: super::disk::DiskWorker,
    disk_device: Mutex<Option<String>>,
    gpu: super::gpu::GpuWorker,
    gpu_device: Mutex<(Option<String>, Option<String>)>,
    commands: Sender<Command>,
    latest: Arc<Mutex<Option<(Instant, BaseSnapshot)>>>,
    history: Arc<Mutex<Option<HistorySnapshot>>>,
    history_events: Receiver<HistoryEvent>,
    import_result: Arc<Mutex<Option<Result<LegacyImportResult, String>>>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl MonitorWorker {
    /// # Errors
    /// Returns the OS error if the sampling thread cannot be started.
    pub fn start() -> io::Result<Self> {
        Self::start_inner(None)
    }

    /// Starts desktop-owned history alongside sampling, independent of all windows.
    /// # Errors
    /// Returns an OS error if the sampling thread cannot be started. History I/O
    /// failures are reported in `history_snapshot` and `history_events`.
    pub fn start_with_history(root: PathBuf) -> io::Result<Self> {
        Self::start_inner(Some(root))
    }

    fn start_inner(root: Option<PathBuf>) -> io::Result<Self> {
        let disk = super::disk::DiskWorker::start()?;
        let gpu = super::gpu::GpuWorker::start()?;
        let (commands, receiver) = mpsc::channel();
        let (history_sender, history_events) = mpsc::channel();
        let history = Arc::new(Mutex::new(None));
        let import_result = Arc::new(Mutex::new(None));
        let import_output = Arc::clone(&import_result);
        let history_output = Arc::clone(&history);
        let latest = Arc::new(Mutex::new(None));
        let output = Arc::clone(&latest);
        let thread = thread::Builder::new()
            .name("base-monitor".into())
            .spawn(move || {
                let mut source = SystemCounters::new();
                let mut cpu = super::cpu::CpuUsage::default();
                let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
                let mut refresh_interval = Duration::from_secs(1);
                let mut recorder = root.as_ref().and_then(|root| {
                    let result = HistoryRecorder::open(root);
                    let windows_error = result.as_ref().err().and_then(crate::history::windows_error);
                    let error = result.as_ref().err().map(ToString::to_string);
                    let imported = result.as_ref().ok().and_then(HistoryRecorder::import_summary).unwrap_or_default();
                    let recovery = result.as_ref().ok().and_then(HistoryRecorder::recovery_status).unwrap_or_default();
                    let state = HistorySnapshot {
                        rows: result.as_ref().map_or_else(|_| Vec::new(), HistoryRecorder::rows),
                        status: error.as_ref().map_or_else(|| format!("历史已读取：{}\n{imported}\n{recovery}", root.join(crate::history::HISTORY_FILE).display()), |error| format!("读取历史失败；为保留原文件，已停止历史写入。请检查文件后重启：{error}")),
                        error: error.clone(),
                    };
                    if let Ok(mut slot) = history_output.lock() { *slot = Some(state); }
                    let _ = history_sender.send(HistoryEvent { operation: "load", error, windows_error, details:format!("{} {recovery}", root.join(crate::history::HISTORY_FILE).display()) });
                    result.ok()
                });
                let mut previous_error = None;
                loop {
                    let mut snapshot = monitor.observe(source.sample());
                    snapshot.cpu_percent = cpu.sample(snapshot.cpu_percent);
                    let observed_at = Instant::now();
                    if let Some(recorder) = recorder.as_mut() {
                        let save_error = recorder.observe(&snapshot, LocalDate::now()).err();
                        let windows_error = save_error.as_ref().and_then(crate::history::windows_error);
                        let error = save_error.map(|error| error.to_string());
                        if error != previous_error {
                            let _ = history_sender.send(HistoryEvent { operation: "save", error: error.clone(), windows_error, details: "native traffic saved".into() });
                            previous_error.clone_from(&error);
                        }
                        if let Ok(mut slot) = history_output.lock() {
                            *slot = Some(HistorySnapshot {
                                rows: recorder.rows(),
                                status: error.as_ref().map_or_else(|| format!("历史记录正常；有效采样自动保存。文件：{}\n{}\n{}", root.as_ref().expect("recorder has root").join(crate::history::HISTORY_FILE).display(), recorder.import_summary().unwrap_or_default(),recorder.recovery_status().unwrap_or_default()), |error| format!("保存失败；新增流量暂存在内存，下次采样重试。请检查目录权限和可用空间：{error}")),
                                error,
                            });
                        }
                    }
                    if let Ok(mut slot) = output.lock() {
                        *slot = Some((observed_at, snapshot));
                    }
                    match receiver.recv_timeout(refresh_interval) {
                        Ok(Command::Select(selection)) => monitor.select(selection),
                        Ok(Command::CpuUsage(method)) => cpu.select(method),
                        Ok(Command::RefreshInterval(interval)) => refresh_interval = interval,
                        Ok(Command::Reset) => {
                            monitor.reset();
                            cpu.reset();
                        }
                        Ok(Command::Import(import)) => {
                            let result = recorder.as_mut().map_or_else(|| Err(io::Error::other("历史存储不可用；请先修复读取错误并重启")), |recorder| recorder.import_legacy(&import));
                            let windows_error = result.as_ref().err().and_then(crate::history::windows_error);
                            let error = result.as_ref().err().map(ToString::to_string);
                            let details = result.as_ref().map_or_else(|_| import.summary(), |result| result.summary.clone());
                            // Publish the committed rows before acknowledging import completion.
                            // UI readers never reopen the history file or wait for a new sample.
                            if result.is_ok() {
                                if let (Some(recorder),Ok(mut slot))=(recorder.as_ref(),history_output.lock()) {
                                    *slot=Some(HistorySnapshot {rows:recorder.rows(),status:details.clone(),error:None});
                                }
                            }
                            let _ = history_sender.send(HistoryEvent { operation:"import", error, windows_error, details });
                            if let Ok(mut slot) = import_output.lock() { *slot = Some(result.map_err(|error| error.to_string())); }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })?;
        Ok(Self {
            disk,
            disk_device: Mutex::new(None),
            gpu,
            gpu_device: Mutex::new((None, None)),
            commands,
            latest,
            history,
            history_events,
            import_result,
            thread: Some(thread),
        })
    }

    pub fn select(&self, selection: NetworkSelection) {
        let _ = self.commands.send(Command::Select(selection));
    }
    /// Changes CPU usage collection on its owner thread, without blocking the UI.
    pub fn set_cpu_usage_method(&self, method: super::CpuUsageMethod) {
        let _ = self.commands.send(Command::CpuUsage(method));
    }
    pub fn reset(&self) {
        self.disk.reset();
        self.gpu.reset();
        let _ = self.commands.send(Command::Reset);
    }
    /// Ends desktop-owned sampling/history without blocking the UI on worker teardown.
    pub fn request_stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// Applies the saved device preference without querying any driver on the caller.
    pub fn select_gpu(&self, device: Option<String>) {
        self.select_gpu_current(device, None);
    }
    /// Updates the persistent hardware choice without running storage queries on the caller.
    pub fn select_disk(&self, device: Option<String>) {
        if let Ok(mut selected) = self.disk_device.lock() {
            *selected = device;
        }
    }

    /// Session-only disambiguation for identical adapters; the LUID is never persisted.
    pub fn select_gpu_current(&self, device: Option<String>, current_luid: Option<String>) {
        if let Ok(mut selected) = self.gpu_device.lock() {
            *selected = (device, current_luid);
        }
    }

    /// Returns session disambiguation without probing the GPU or persisting a LUID.
    #[must_use]
    pub fn gpu_current_luid(&self) -> Option<String> {
        self.gpu_device
            .lock()
            .ok()
            .and_then(|selection| selection.1.clone())
    }

    /// Queues the confirmed snapshot on the history owner; never opens a second writer.
    pub fn import_history(&self, import: LegacyHistoryImport) {
        let _ = self.commands.send(Command::Import(import));
    }

    #[must_use]
    pub fn take_import_result(&self) -> Option<Result<LegacyImportResult, String>> {
        self.import_result.try_lock().ok()?.take()
    }

    /// Change the actual sampler cadence. Display settings validate 250–3000 ms.
    /// # Errors
    /// Rejects intervals outside the supported range without altering collection.
    pub fn set_refresh_interval(&self, interval: Duration) -> Result<(), String> {
        if !(Duration::from_millis(250)..=Duration::from_millis(3000)).contains(&interval) {
            return Err("刷新间隔必须为 250–3000 毫秒。".into());
        }
        self.gpu.set_interval(interval);
        self.disk.set_interval(interval);
        self.commands
            .send(Command::RefreshInterval(interval))
            .map_err(|_| "基础采样线程已停止。".into())
    }
    #[must_use]
    pub fn history_snapshot(&self) -> Option<HistorySnapshot> {
        self.history.try_lock().ok()?.clone()
    }

    #[must_use]
    pub fn history_events(&self) -> Vec<HistoryEvent> {
        self.history_events.try_iter().collect()
    }

    /// A busy mailbox never stalls the UI; old data is explicitly unavailable.
    #[must_use]
    pub fn snapshot(&self) -> Option<BaseSnapshot> {
        self.snapshot_observation().map(|(_, snapshot)| snapshot)
    }
    /// Returns the existing mailbox publication identity with its current effective metrics.
    /// This is not a complete sequence of raw samples; the mailbox still coalesces publications.
    #[must_use]
    pub fn snapshot_observation(&self) -> Option<(Instant, BaseSnapshot)> {
        let slot = self.latest.try_lock().ok()?;
        let (at, snapshot) = slot.as_ref()?;
        let mut snapshot = snapshot.clone();
        if let Ok(selected) = self.disk_device.try_lock() {
            snapshot.disk = self.disk.snapshot(selected.as_deref());
        }
        if let Ok(selected) = self.gpu_device.try_lock() {
            snapshot.gpu = self
                .gpu
                .snapshot(selected.0.as_deref(), selected.1.as_deref());
        }
        if at.elapsed() > Duration::from_secs(5) {
            snapshot.network = Reading::Unavailable("采样已中断".into());
            snapshot.cpu_percent = Reading::Unavailable("采样已中断".into());
            snapshot.cpu_frequency_ghz = Reading::Unavailable("采样已中断".into());
            snapshot.memory = super::MemoryReading::Unavailable { error_code: 1460 };
        }
        Some((*at, snapshot))
    }
}

impl Drop for MonitorWorker {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
