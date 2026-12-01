//! Ordinary-permission network, CPU and physical memory snapshots.
#![allow(unsafe_code, reason = "audited Win32 memory query boundary")]

use std::collections::BTreeMap;
use std::mem::size_of;
use std::time::Duration;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

mod cpu;
pub use cpu::CpuUsageMethod;
mod disk;
mod frequency;
pub use disk::{DiskCounters, DiskDevice, DiskIdleCounter, DiskSnapshot, SystemDiskCounters};
mod gpu;
pub(crate) mod system;
pub use gpu::{GpuCounters, GpuDevice, GpuEngineCounter, GpuSnapshot, SystemGpuCounters};
pub use system::SystemCounters;
mod worker;
pub use crate::history::{HistoryEvent, HistorySnapshot, MeasuredTraffic};
pub use worker::MonitorWorker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryReading {
    Available { used_bytes: u64, total_bytes: u64 },
    Unavailable { error_code: i32 },
}

/// Shared connection choice for base monitoring and future history/ process consumers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    /// Total processor performance times highest nominal frequency, in GHz.
    pub cpu_frequency_ghz: Reading<f64>,
    pub memory: MemoryReading,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetworkRate {
    pub download_bytes_per_second: f64,
    pub upload_bytes_per_second: f64,
}
impl NetworkRate {
    /// Both directions belong to this one validated base interval; unknown values are never zero.
    #[must_use]
    pub fn total_bytes_per_second(self) -> Option<f64> {
        let total = self.upload_bytes_per_second + self.download_bytes_per_second;
        (self.upload_bytes_per_second.is_finite()
            && self.upload_bytes_per_second >= 0.0
            && self.download_bytes_per_second.is_finite()
            && self.download_bytes_per_second >= 0.0
            && total.is_finite())
        .then_some(total)
    }
}

#[derive(Clone, Debug)]
pub struct BaseSnapshot {
    pub interface_session_traffic: Vec<InterfaceSessionTraffic>,
    /// Exact bytes from one validated interval, never reconstructed from display rates.
    pub measured_traffic: Option<MeasuredTraffic>,
    pub network: Reading<NetworkRate>,
    pub cpu_percent: Reading<f64>,
    pub gpu: GpuSnapshot,
    pub disk: DiskSnapshot,
    pub cpu_frequency_ghz: Reading<f64>,
    pub memory: MemoryReading,
    pub interfaces: Vec<InterfaceCounters>,
    pub selection: NetworkSelection,
    pub effective_interfaces: Vec<u64>,
    pub interval: Option<Duration>,
}

// Preserve snapshot-based callers at the sampling boundary. History consumes only
// the measured interval and has no dependency on this presentation snapshot.
impl From<&BaseSnapshot> for Option<MeasuredTraffic> {
    fn from(snapshot: &BaseSnapshot) -> Self {
        snapshot.measured_traffic
    }
}

#[derive(Clone, Copy, Debug)]
pub struct InterfaceSessionTraffic {
    pub id: u64,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}

impl BaseSnapshot {
    #[must_use]
    pub fn network_text(&self) -> String {
        match &self.network {
            Reading::Sampling => crate::localization::text("ui.upload_download_sampling").into(),
            Reading::Unavailable(error) => {
                crate::localization::format("ui.upload_download_unavailable", &[&error.to_string()])
            }
            Reading::Available(rate) => crate::localization::format(
                "ui.upload_kib_s_download_kib_s",
                &[
                    &format!("{:.1}", rate.upload_bytes_per_second / 1024.0),
                    &format!("{:.1}", rate.download_bytes_per_second / 1024.0),
                ],
            ),
        }
    }

    #[must_use]
    pub fn cpu_text(&self) -> String {
        match &self.cpu_percent {
            Reading::Sampling => crate::localization::text("ui.cpu_sampling").into(),
            Reading::Unavailable(error) => {
                crate::localization::format("ui.cpu_unavailable", &[&error.to_string()])
            }
            Reading::Available(value) => {
                crate::localization::format("ui.cpu_2", &[&format!("{value:.1}")])
            }
        }
    }

    #[must_use]
    pub fn selection_text(&self) -> String {
        let mode = crate::localization::text(match self.selection {
            NetworkSelection::Automatic => "ui.auto",
            NetworkSelection::All => "ui.all_excluding_loopback",
            NetworkSelection::Interface(_) => "ui.selected_interface",
        });
        let names: Vec<_> = self
            .interfaces
            .iter()
            .filter(|i| self.effective_interfaces.contains(&i.id))
            .map(|i| i.name.as_str())
            .collect();
        crate::localization::format(
            "ui.selected_effective",
            &[
                mode,
                &if names.is_empty() {
                    crate::localization::text("ui.none").into()
                } else {
                    names.join("、")
                },
            ],
        )
    }
}

pub struct BaseMonitor {
    interface_previous: Option<(Duration, Vec<InterfaceCounters>)>,
    interface_totals: BTreeMap<u64, InterfaceSessionTraffic>,
    sequence: u64,
    selection: NetworkSelection,
    previous: Option<CounterSample>,
}

impl BaseMonitor {
    #[must_use]
    pub const fn new(selection: NetworkSelection) -> Self {
        Self {
            interface_previous: None,
            interface_totals: BTreeMap::new(),
            sequence: 0,
            selection,
            previous: None,
        }
    }

    pub fn select(&mut self, selection: NetworkSelection) {
        if self.selection != selection {
            self.selection = selection;
            self.previous = None;
        }
    }

    /// Discard counters across suspend/resume or a known collection interruption.
    pub fn reset(&mut self) {
        self.previous = None;
        self.interface_previous = None;
    }

    fn observe_interface_traffic(
        &mut self,
        current: &CounterSample,
    ) -> Vec<InterfaceSessionTraffic> {
        let Ok(interfaces) = &current.interfaces else {
            self.interface_previous = None;
            return Vec::new();
        };
        for interface in interfaces {
            let total =
                self.interface_totals
                    .entry(interface.id)
                    .or_insert(InterfaceSessionTraffic {
                        id: interface.id,
                        download_bytes: 0,
                        upload_bytes: 0,
                    });
            if let Some((elapsed, old_interfaces)) = &self.interface_previous {
                if current
                    .elapsed
                    .checked_sub(*elapsed)
                    .is_some_and(|duration| {
                        !duration.is_zero() && duration <= Duration::from_secs(5)
                    })
                {
                    if let Some(old) = old_interfaces
                        .iter()
                        .find(|old| old.id == interface.id && old.connected && interface.connected)
                    {
                        if let Some((download, upload)) = interface
                            .download_bytes
                            .checked_sub(old.download_bytes)
                            .zip(interface.upload_bytes.checked_sub(old.upload_bytes))
                        {
                            total.download_bytes = total.download_bytes.saturating_add(download);
                            total.upload_bytes = total.upload_bytes.saturating_add(upload);
                        }
                    }
                }
            }
        }
        self.interface_previous = Some((current.elapsed, interfaces.clone()));
        interfaces
            .iter()
            .filter_map(|interface| self.interface_totals.get(&interface.id).copied())
            .collect()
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
        let interface_session_traffic = self.observe_interface_traffic(&current);
        self.sequence += 1;
        let mut measured_traffic = None;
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
                            measured_traffic = Some(MeasuredTraffic {
                                sequence: self.sequence,
                                download_bytes: received,
                                upload_bytes: sent,
                            });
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
            measured_traffic = None;
            network = Reading::Unavailable("没有已连接的所选网卡".into());
        }
        if let Err(error) = &current.interfaces {
            network = Reading::Unavailable(error.clone());
        }
        if let Err(error) = &current.cpu {
            cpu_percent = Reading::Unavailable(error.clone());
        }
        let snapshot = BaseSnapshot {
            interface_session_traffic,
            measured_traffic,
            network,
            cpu_percent,
            gpu: GpuSnapshot::default(),
            disk: DiskSnapshot::default(),
            cpu_frequency_ghz: current.cpu_frequency_ghz.clone(),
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
            } if total_bytes > 0 => crate::localization::format(
                "ui.memory_mib_mib",
                &[
                    &(used_bytes / (1024 * 1024)).to_string(),
                    &(total_bytes / (1024 * 1024)).to_string(),
                    &(used_bytes.saturating_mul(100) / total_bytes).to_string(),
                ],
            ),
            Self::Available { .. } => crate::localization::text("ui.memory_unavailable").to_owned(),
            Self::Unavailable { error_code } => crate::localization::format(
                "ui.memory_unavailable_error_0x",
                &[&format!("{error_code:08X}")],
            ),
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
