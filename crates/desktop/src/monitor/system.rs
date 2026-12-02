//! Windows owns the table allocation; callers receive only copied Rust values.
use super::{CounterSample, CpuCounters, MemoryReading, SamplingError};
pub(crate) use crate::network::interfaces;
use std::time::Instant;
use windows::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetActiveProcessorGroupCount, GetSystemTimes},
};

pub struct SystemCounters {
    started: Instant,
    frequency: super::frequency::CpuFrequency,
}

impl Default for SystemCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemCounters {
    #[must_use]
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            frequency: super::frequency::CpuFrequency::default(),
        }
    }

    #[must_use]
    pub fn sample(&mut self) -> CounterSample {
        let (interfaces, automatic_interface) = match interfaces() {
            Ok((interfaces, automatic)) => (Ok(interfaces), automatic),
            Err(error) => (Err(error), None),
        };
        CounterSample {
            elapsed: self.started.elapsed(),
            interfaces,
            automatic_interface,
            cpu: cpu(),
            cpu_frequency_ghz: self.frequency.sample(),
            memory: MemoryReading::sample(),
        }
    }
}

fn cpu() -> Result<CpuCounters, SamplingError> {
    // SAFETY: this read-only query has no pointer parameters and needs no elevation.
    let groups = unsafe { GetActiveProcessorGroupCount() };
    if groups > 1 {
        return Err("当前不支持多处理器组的整机 CPU 统计".into());
    }
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: all three FILETIMEs are distinct writable outputs for this synchronous call.
    unsafe {
        GetSystemTimes(
            Some(&raw mut idle),
            Some(&raw mut kernel),
            Some(&raw mut user),
        )
    }
    .map_err(|e| SamplingError {
        message: format!("GetSystemTimes: {e}"),
        windows_error: Some(e.code().0),
    })?;
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Ok(CpuCounters {
        idle: ticks(idle),
        kernel: ticks(kernel),
        user: ticks(user),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
        monitor::{BaseMonitor, NetworkSelection, Reading},
    };

    #[test]
    fn removed_native_counter_reports_failure_and_reopens_before_displaying_fresh_frequency() {
        let mut source = SystemCounters::new();
        let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
        let settings = DisplaySettings::new(
            vec![MonitorItem::CpuFrequency],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let _ = source.sample();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(matches!(
            source.sample().cpu_frequency_ghz,
            Reading::Available(_)
        ));
        source.frequency.invalidate_counter();
        let failed = monitor.observe(source.sample());
        println!("removed-counter: {:?}", failed.cpu_frequency_ghz);
        assert!(
            matches!(&failed.cpu_frequency_ghz, Reading::Unavailable(error) if error.windows_error.is_some()),
            "{:?}",
            failed.cpu_frequency_ghz
        );
        assert_eq!(settings.content(Some(&failed)).text(), "CPU频率 不可用");
        let baseline = monitor.observe(source.sample());
        assert_eq!(settings.content(Some(&baseline)).text(), "CPU频率 采样中");
        std::thread::sleep(std::time::Duration::from_secs(1));
        let recovered = monitor.observe(source.sample());
        println!("fresh-recovery: {:?}", recovered.cpu_frequency_ghz);
        assert!(
            matches!(recovered.cpu_frequency_ghz, Reading::Available(value) if value.is_finite() && value >= 0.0)
        );
        assert!(settings.content(Some(&recovered)).text().contains("GHz"));
    }
}
