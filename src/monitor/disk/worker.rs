use super::{DiskCounters, DiskSnapshot, SystemDiskCounters};
use crate::monitor::Reading;
use std::{
    io,
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};
enum Command {
    Reset,
    Interval(Duration),
    Stop,
}
pub(in crate::monitor) struct DiskWorker {
    commands: Sender<Command>,
    latest: Arc<Mutex<Option<(Instant, DiskCounters)>>>,
}
impl DiskWorker {
    pub fn start() -> io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let output = Arc::clone(&latest);
        thread::Builder::new()
            .name("disk-monitor".into())
            .spawn(move || {
                let mut source = SystemDiskCounters::new();
                let mut interval = Duration::from_secs(1);
                loop {
                    let started = Instant::now();
                    let mut counters = source.sample();
                    if started.elapsed() > Duration::from_secs(5) {
                        counters.idle = Reading::Unavailable(
                            "磁盘查询超过五秒；丢弃过期采样并重新建立基线".into(),
                        );
                        source.reset();
                    }
                    if let Ok(mut slot) = output.lock() {
                        *slot = Some((Instant::now(), counters));
                    }
                    match receiver.recv_timeout(interval) {
                        Ok(Command::Reset) => source.reset(),
                        Ok(Command::Interval(value)) => interval = value,
                        Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => (),
                    }
                }
            })?;
        Ok(Self { commands, latest })
    }
    pub fn reset(&self) {
        let _ = self.commands.send(Command::Reset);
    }
    pub fn set_interval(&self, interval: Duration) {
        let _ = self.commands.send(Command::Interval(interval));
    }
    pub fn snapshot(&self, selected: Option<&str>) -> DiskSnapshot {
        let Some(slot) = self.latest.try_lock().ok() else {
            return DiskSnapshot::default();
        };
        let Some((at, counters)) = slot.as_ref() else {
            return DiskSnapshot::default();
        };
        let mut snapshot = counters.snapshot(selected);
        if at.elapsed() > Duration::from_secs(5) {
            snapshot.percent = Reading::Unavailable("磁盘采样已中断；其他监控继续工作".into());
        }
        snapshot
    }
}
impl Drop for DiskWorker {
    fn drop(&mut self) {
        // Never wait on a storage driver during desktop exit; the owner releases resources when the call returns.
        let _ = self.commands.send(Command::Stop);
    }
}
