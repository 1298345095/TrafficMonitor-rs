//! Ordinary-permission network, CPU and physical memory snapshots.
#![allow(unsafe_code, reason = "audited Win32 memory query boundary")]

use std::mem::size_of;
use std::time::Duration;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

mod system;
pub use system::SystemCounters;
mod worker;
pub use worker::MonitorWorker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryReading {
    Available { used_bytes: u64, total_bytes: u64 },
    Unavailable { error_code: i32 },
}

/// Shared connection choice for base monitoring and future history/ process consumers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkSelection {
    #[default]
    Automatic,
    Interface(u64),
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reading<T> {
    Sampling,
    Available(T),
    Unavailable(SamplingError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SamplingError {
    pub message: String,
    pub windows_error: Option<i32>,
}

impl From<String> for SamplingError {
    fn from(message: String) -> Self {
        Self {
            message,
            windows_error: None,
        }
    }
}

impl From<&str> for SamplingError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl std::fmt::Display for SamplingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterfaceCounters {
    pub id: u64,
    pub name: String,
    pub connected: bool,
    pub loopback: bool,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}

/// System CPU times; kernel includes idle time, as specified by `GetSystemTimes`.
#[derive(Clone, Copy, Debug)]
pub struct CpuCounters {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// A timestamped observation at the operating-system counter boundary.
pub struct CounterSample {
    pub elapsed: Duration,
    pub interfaces: Result<Vec<InterfaceCounters>, SamplingError>,
    pub automatic_interface: Option<u64>,
    pub cpu: Result<CpuCounters, SamplingError>,
    pub memory: MemoryReading,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetworkRate {
    pub download_bytes_per_second: f64,
    pub upload_bytes_per_second: f64,
}

#[derive(Clone, Debug)]
pub struct BaseSnapshot {
    pub network: Reading<NetworkRate>,
    pub cpu_percent: Reading<f64>,
    pub memory: MemoryReading,
    pub interfaces: Vec<InterfaceCounters>,
    pub selection: NetworkSelection,
    pub effective_interfaces: Vec<u64>,
    pub interval: Option<Duration>,
}

impl BaseSnapshot {
    #[must_use]
    pub fn network_text(&self) -> String {
        match &self.network {
            Reading::Sampling => "上传 / 下载：采样中…".into(),
            Reading::Unavailable(error) => format!("上传 / 下载：不可用（{error}）"),
            Reading::Available(rate) => format!(
                "上传：{:.1} KiB/s    下载：{:.1} KiB/s",
                rate.upload_bytes_per_second / 1024.0,
                rate.download_bytes_per_second / 1024.0
            ),
        }
    }

    #[must_use]
    pub fn cpu_text(&self) -> String {
        match &self.cpu_percent {
            Reading::Sampling => "CPU：采样中…".into(),
            Reading::Unavailable(error) => format!("CPU：不可用（{error}）"),
            Reading::Available(value) => format!("CPU：{value:.1}%"),
        }
    }

    #[must_use]
    pub fn selection_text(&self) -> String {
        let mode = match self.selection {
            NetworkSelection::Automatic => "自动",
            NetworkSelection::All => "全部（不含回环）",
            NetworkSelection::Interface(_) => "指定连接",
        };
        let names: Vec<_> = self
            .interfaces
            .iter()
            .filter(|i| self.effective_interfaces.contains(&i.id))
            .map(|i| i.name.as_str())
            .collect();
        format!(
            "当前选择：{mode}；生效：{}",
            if names.is_empty() {
                "无".into()
            } else {
                names.join("、")
            }
        )
    }
}

pub struct BaseMonitor {
    selection: NetworkSelection,
    previous: Option<CounterSample>,
}

impl BaseMonitor {
    #[must_use]
    pub const fn new(selection: NetworkSelection) -> Self {
        Self {
            selection,
            previous: None,
        }
    }

    pub fn select(&mut self, selection: NetworkSelection) {
        if self.selection != selection {
            self.selection = selection;
            self.reset();
        }
    }

    /// Discard counters across suspend/resume or a known collection interruption.
    pub fn reset(&mut self) {
        self.previous = None;
    }

    fn includes(&self, interface: &InterfaceCounters, automatic: Option<u64>) -> bool {
        interface.connected
            && match self.selection {
                NetworkSelection::Automatic => Some(interface.id) == automatic,
                NetworkSelection::Interface(id) => interface.id == id,
                NetworkSelection::All => !interface.loopback,
            }
    }

    #[must_use]
    pub fn observe(&mut self, current: CounterSample) -> BaseSnapshot {
        let interfaces = current.interfaces.clone().unwrap_or_default();
        let selected: Vec<_> = interfaces
            .iter()
            .filter(|i| self.includes(i, current.automatic_interface))
            .collect();
        let interval = self
            .previous
            .as_ref()
            .and_then(|p| current.elapsed.checked_sub(p.elapsed));
        let mut network = Reading::Sampling;
        let mut cpu_percent = Reading::Sampling;
        if let Some(previous) = &self.previous {
            if let Some(interval) =
                interval.filter(|d| !d.is_zero() && *d <= Duration::from_secs(5))
            {
                if let Ok(old) = &previous.interfaces {
                    let old_selected: Vec<_> = old
                        .iter()
                        .filter(|i| self.includes(i, previous.automatic_interface))
                        .collect();
                    if old_selected.len() == selected.len() {
                        let delta = selected.iter().try_fold(
                            (0_u64, 0_u64),
                            |(received, sent), interface| {
                                let old = old_selected.iter().find(|i| i.id == interface.id)?;
                                Some((
                                    received.checked_add(
                                        interface.download_bytes.checked_sub(old.download_bytes)?,
                                    )?,
                                    sent.checked_add(
                                        interface.upload_bytes.checked_sub(old.upload_bytes)?,
                                    )?,
                                ))
                            },
                        );
                        #[allow(
                            clippy::cast_precision_loss,
                            reason = "rates are approximate floating point display values"
                        )]
                        if let Some((received, sent)) = delta {
                            network = Reading::Available(NetworkRate {
                                download_bytes_per_second: received as f64 / interval.as_secs_f64(),
                                upload_bytes_per_second: sent as f64 / interval.as_secs_f64(),
                            });
                        }
                    }
                }
                if let (Ok(old), Ok(new)) = (&previous.cpu, &current.cpu) {
                    let usage = (|| {
                        let total = new
                            .kernel
                            .checked_sub(old.kernel)?
                            .checked_add(new.user.checked_sub(old.user)?)?;
                        let busy = total.checked_sub(new.idle.checked_sub(old.idle)?)?;
                        #[allow(
                            clippy::cast_precision_loss,
                            reason = "percentage is an approximate display value"
                        )]
                        (total > 0).then_some(100.0 * busy as f64 / total as f64)
                    })();
                    if let Some(usage) = usage {
                        cpu_percent = Reading::Available(usage);
                    }
                }
            }
        }
        if selected.is_empty() {
            network = Reading::Unavailable("没有已连接的所选网卡".into());
        }
        if let Err(error) = &current.interfaces {
            network = Reading::Unavailable(error.clone());
        }
        if let Err(error) = &current.cpu {
            cpu_percent = Reading::Unavailable(error.clone());
        }
        let snapshot = BaseSnapshot {
            network,
            cpu_percent,
            memory: current.memory,
            selection: self.selection,
            effective_interfaces: selected.iter().map(|i| i.id).collect(),
            interfaces,
            interval,
        };
        self.previous = Some(current);
        snapshot
    }
}

impl MemoryReading {
    #[must_use]
    pub fn display_text(self) -> String {
        match self {
            Self::Available {
                used_bytes,
                total_bytes,
            } if total_bytes > 0 => format!(
                "内存：{} MiB / {} MiB ({}%)",
                used_bytes / (1024 * 1024),
                total_bytes / (1024 * 1024),
                used_bytes.saturating_mul(100) / total_bytes
            ),
            Self::Available { .. } => "内存：不可用".to_owned(),
            Self::Unavailable { error_code } => format!("内存：不可用（错误 0x{error_code:08X}）"),
        }
    }

    #[must_use]
    pub fn sample() -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Win32 MEMORYSTATUSEX is 64 bytes"
        )]
        let length = size_of::<MEMORYSTATUSEX>() as u32;
        let mut status = MEMORYSTATUSEX {
            dwLength: length,
            ..Default::default()
        };
        // SAFETY: status has the required size and remains writable for this synchronous call.
        match unsafe { GlobalMemoryStatusEx(&raw mut status) } {
            Ok(()) => Self::Available {
                used_bytes: status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
                total_bytes: status.ullTotalPhys,
            },
            Err(error) => Self::Unavailable {
                error_code: error.code().0,
            },
        }
    }
}
