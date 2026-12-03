use super::{GpuCounters, GpuSnapshot, SystemGpuCounters};
use crate::monitor::Reading;
use arc_swap::ArcSwapOption;
use std::{
    io,
    sync::{
        Arc,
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

pub(in crate::monitor) struct GpuWorker {
    commands: Sender<Command>,
    latest: Arc<ArcSwapOption<(Instant, GpuCounters)>>,
}

impl GpuWorker {
    pub fn start() -> io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let latest = Arc::new(ArcSwapOption::empty());
        let output = Arc::clone(&latest);
        thread::Builder::new()
            .name("gpu-monitor".into())
            .spawn(move || {
                let mut source = SystemGpuCounters::new();
                let mut interval = Duration::from_secs(1);
                loop {
                    let counters = source.sample();
                    output.store(Some(Arc::new((Instant::now(), counters))));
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
    pub fn snapshot(&self, selected: Option<&str>, current_luid: Option<&str>) -> GpuSnapshot {
        let Some(observation) = self.latest.load_full() else {
            return GpuSnapshot::default();
        };
        let (at, counters) = observation.as_ref();
        let mut snapshot = counters.snapshot_for_device(selected, current_luid);
        if at.elapsed() > Duration::from_secs(5) {
            snapshot.percent = Reading::Unavailable("GPU 采样已中断；其他监控继续工作".into());
        }
        snapshot
    }
}

impl Drop for GpuWorker {
    fn drop(&mut self) {
        // Do not wait on a driver call during desktop exit. The detached owner releases
        // its query on receipt; process teardown also releases native resources.
        let _ = self.commands.send(Command::Stop);
    }
}
