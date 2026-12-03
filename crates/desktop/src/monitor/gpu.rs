//! GPU Engine percentage: sum processes by engine type, then take the busiest type.
//! Automatic mode matches the pinned Lite aggregation across all hardware adapters.
use super::{Reading, SamplingError};
use std::collections::BTreeMap;

mod native;
pub use native::SystemGpuCounters;
mod worker;
pub(super) use worker::GpuWorker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuDevice {
    /// Current adapter LUID, used only for PDH binding and explicit session selection.
    pub id: String,
    /// Persistent hardware descriptor: vendor/device/subsystem/revision and description.
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct GpuEngineCounter {
    pub device_id: String,
    pub engine_type: String,
    pub percent: Reading<f64>,
}

#[derive(Clone, Debug)]
pub struct GpuCounters {
    pub devices: Vec<GpuDevice>,
    pub engines: Reading<Vec<GpuEngineCounter>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GpuSnapshot {
    pub devices: Vec<GpuDevice>,
    pub selected_device: Option<String>,
    pub effective_device: Option<String>,
    pub percent: Reading<f64>,
}

impl Default for GpuSnapshot {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            selected_device: None,
            effective_device: None,
            percent: Reading::Sampling,
        }
    }
}

impl GpuCounters {
    #[must_use]
    pub fn snapshot(&self, selected_device: Option<&str>) -> GpuSnapshot {
        self.snapshot_for_device(selected_device, None)
    }

    /// A current-session LUID can disambiguate identical descriptors. Never persist it:
    /// Windows can change or reuse LUIDs on a subsequent boot.
    #[must_use]
    pub fn snapshot_for_device(
        &self,
        selected_device: Option<&str>,
        current_luid: Option<&str>,
    ) -> GpuSnapshot {
        let matches: Vec<_> = self
            .devices
            .iter()
            .filter(|d| Some(d.key.as_str()) == selected_device)
            .collect();
        let selected_id = current_luid
            .filter(|id| matches.iter().any(|d| d.id == *id))
            .or_else(|| {
                (current_luid.is_none() && matches.len() == 1).then(|| matches[0].id.as_str())
            });
        let percent = if selected_device.is_some() && current_luid.is_none() && matches.len() > 1 {
            Reading::Unavailable(
                "多个 GPU 具有相同硬件描述，无法唯一恢复所选设备；请重新选择本次使用的 GPU".into(),
            )
        } else if let Reading::Unavailable(error) = &self.engines {
            Reading::Unavailable(error.clone())
        } else if selected_device.is_some() && selected_id.is_none() {
            Reading::Unavailable("所选 GPU 已移除或不可用；保留选择并等待设备恢复".into())
        } else if self.devices.is_empty() {
            Reading::Unavailable("没有可用的硬件 GPU".into())
        } else {
            match &self.engines {
                Reading::Sampling => Reading::Sampling,
                Reading::Unavailable(error) => Reading::Unavailable(error.clone()),
                Reading::Available(engines) => aggregate(
                    engines
                        .iter()
                        .filter(|e| selected_id.is_none_or(|id| e.device_id == id)),
                ),
            }
        };
        GpuSnapshot {
            devices: self.devices.clone(),
            selected_device: selected_device.map(str::to_owned),
            effective_device: selected_id.map(str::to_owned),
            percent,
        }
    }
}

fn aggregate<'a>(engines: impl Iterator<Item = &'a GpuEngineCounter>) -> Reading<f64> {
    let mut totals = BTreeMap::<&str, f64>::new();
    for engine in engines {
        match &engine.percent {
            Reading::Available(percent) if percent.is_finite() && *percent >= 0.0 => {
                *totals.entry(&engine.engine_type).or_default() += percent;
            }
            Reading::Unavailable(error) => return Reading::Unavailable(error.clone()),
            Reading::Sampling => return Reading::Sampling,
            Reading::Available(_) => return Reading::Unavailable("GPU 计数器返回无效数值".into()),
        }
    }
    if totals.is_empty() {
        Reading::Unavailable(SamplingError::from(
            "所选 GPU 没有可用的 GPU Engine 计数器（需要 WDDM 2.0 驱动）",
        ))
    } else {
        Reading::Available(
            totals
                .values()
                .copied()
                .fold(0.0, f64::max)
                .clamp(0.0, 100.0),
        )
    }
}

impl GpuSnapshot {
    #[must_use]
    pub fn status_text(&self) -> String {
        let device = self.selected_device.as_ref().map_or_else(
            || "自动：全部硬件 GPU".to_owned(),
            |id| {
                self.devices.iter().find(|d| &d.key == id).map_or_else(
                    || format!("已移除 GPU ({id})"),
                    |d| {
                        self.effective_device
                            .as_ref()
                            .map_or_else(|| d.name.clone(), |id| format!("{} ({id})", d.name))
                    },
                )
            },
        );
        let value = match &self.percent {
            Reading::Sampling => "采样中".into(),
            Reading::Available(percent) => format!("{percent:.1}%"),
            Reading::Unavailable(error) => format!("不可用：{error}"),
        };
        format!("{device}：{value}。统计：按引擎类型合计进程利用率，取最大值并限制为 0–100%。")
    }
}
