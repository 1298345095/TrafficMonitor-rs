use super::{DiskCounters, DiskSnapshot, SystemDiskCounters};
use crate::monitor::{Reading, device_worker::DeviceWorker};
use std::{
    io,
    time::{Duration, Instant},
};

pub(in crate::monitor) type DiskWorker = DeviceWorker<DiskCounters>;

impl DiskWorker {
    pub fn start() -> io::Result<Self> {
        Self::spawn(
            "disk-monitor",
            SystemDiskCounters::new,
            |source| {
                let started = Instant::now();
                let mut counters = source.sample();
                if started.elapsed() > Duration::from_secs(5) {
                    counters.idle =
                        Reading::Unavailable("磁盘查询超过五秒；丢弃过期采样并重新建立基线".into());
                    source.reset();
                }
                counters
            },
            SystemDiskCounters::reset,
        )
    }

    pub fn snapshot(&self, selected: Option<&str>) -> DiskSnapshot {
        let Some(observation) = self.observation() else {
            return DiskSnapshot::default();
        };
        let (at, counters) = observation.as_ref();
        let mut snapshot = counters.snapshot(selected);
        if at.elapsed() > Duration::from_secs(5) {
            snapshot.percent = Reading::Unavailable("磁盘采样已中断；其他监控继续工作".into());
        }
        snapshot
    }
}
