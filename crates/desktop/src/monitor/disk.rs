//! Lite disk utilization is the rounded complement of `PhysicalDisk % Idle Time`.
use super::{Reading, SamplingError};
mod native;
pub use native::SystemDiskCounters;
mod worker;
pub(super) use worker::DiskWorker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskDevice {
    /// Current PDH instance (disk number and volume letters), never a persistent identity.
    pub instance: String,
    /// Hardware serial/vendor/product descriptor, absent when continuity cannot be proven.
    pub key: Option<String>,
    pub identity_error: Option<SamplingError>,
}

#[derive(Clone, Debug)]
pub struct DiskIdleCounter {
    pub instance: String,
    pub idle_percent: Reading<f64>,
}

#[derive(Clone, Debug)]
pub struct DiskCounters {
    pub devices: Vec<DiskDevice>,
    pub idle: Reading<Vec<DiskIdleCounter>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiskSnapshot {
    pub devices: Vec<DiskDevice>,
    pub selected_device: Option<String>,
    pub effective_instance: Option<String>,
    pub percent: Reading<f64>,
}

impl Default for DiskSnapshot {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            selected_device: None,
            effective_instance: None,
            percent: Reading::Sampling,
        }
    }
}

impl DiskCounters {
    #[must_use]
    pub fn snapshot(&self, selected: Option<&str>) -> DiskSnapshot {
        let matching: Vec<_> = self
            .devices
            .iter()
            .filter(|d| d.key.as_deref() == selected && selected.is_some())
            .collect();
        let instance = if selected.is_none() {
            Some("_Total")
        } else if matching.len() == 1 {
            Some(matching[0].instance.as_str())
        } else {
            None
        };
        let percent = if let Reading::Unavailable(error) = &self.idle {
            Reading::Unavailable(error.clone())
        } else if instance.is_none() {
            Reading::Unavailable(
                if matching.len() > 1 {
                    "多个磁盘具有相同硬件标识，无法唯一恢复选择"
                } else {
                    "所选磁盘已移除或硬件标识不可用；保留选择并等待恢复"
                }
                .into(),
            )
        } else {
            match &self.idle {
                Reading::Sampling => Reading::Sampling,
                Reading::Unavailable(error) => Reading::Unavailable(error.clone()),
                Reading::Available(values) => values
                    .iter()
                    .find(|v| Some(v.instance.as_str()) == instance)
                    .map_or_else(
                        || {
                            Reading::Unavailable(
                                "所选磁盘没有可用的 PhysicalDisk 空闲时间计数器".into(),
                            )
                        },
                        |v| match &v.idle_percent {
                            Reading::Available(idle) if idle.is_finite() => {
                                Reading::Available((100.0 - idle.clamp(0.0, 100.0)).round())
                            }
                            Reading::Available(_) => {
                                Reading::Unavailable("磁盘计数器返回无效数值".into())
                            }
                            Reading::Sampling => Reading::Sampling,
                            Reading::Unavailable(error) => Reading::Unavailable(error.clone()),
                        },
                    ),
            }
        };
        DiskSnapshot {
            devices: self.devices.clone(),
            selected_device: selected.map(str::to_owned),
            effective_instance: instance.map(str::to_owned),
            percent,
        }
    }
}

impl DiskSnapshot {
    #[must_use]
    pub fn status_text(&self) -> String {
        let device = self
            .effective_instance
            .as_deref()
            .unwrap_or("所选磁盘不可用");
        let value = match &self.percent {
            Reading::Sampling => "采样中".into(),
            Reading::Available(value) => format!("{value:.0}%"),
            Reading::Unavailable(error) => format!("不可用：{error}"),
        };
        format!(
            "{device}：{value}。统计：PhysicalDisk 空闲比例限制到 0–100 后，四舍五入 100−空闲；_Total 采用 Windows 总计数器。"
        )
    }
}
