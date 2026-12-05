use super::{GpuCounters, GpuSnapshot, SystemGpuCounters};
use crate::monitor::{Reading, device_worker::DeviceWorker};
use std::{io, time::Duration};

pub(in crate::monitor) type GpuWorker = DeviceWorker<GpuCounters>;

impl GpuWorker {
    pub fn start() -> io::Result<Self> {
        Self::spawn(
            "gpu-monitor",
            SystemGpuCounters::new,
            SystemGpuCounters::sample,
            SystemGpuCounters::reset,
        )
    }

    pub fn snapshot(&self, selected: Option<&str>, current_luid: Option<&str>) -> GpuSnapshot {
        let Some(observation) = self.observation() else {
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
