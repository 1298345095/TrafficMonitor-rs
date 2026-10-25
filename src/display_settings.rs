//! One validated display model, shared by native settings, taskbar and persistence.
use crate::localization::text;
use crate::monitor::{BaseSnapshot, MemoryReading, Reading};
use crate::process_monitor::{CaptureState, Direction};
use crate::process_ranking::ProcessRanking;
use crate::user_data::UserData;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorItem {
    Upload,
    Download,
    Cpu,
    Memory,
    CpuFrequency,
    Gpu,
    Disk,
    ProcessUpload,
    ProcessDownload,
    TotalSpeed,
    TodayTraffic,
}

impl MonitorItem {
    pub const ALL: [Self; 11] = [
        Self::Upload,
        Self::Download,
        Self::Cpu,
        Self::Memory,
        Self::CpuFrequency,
        Self::Gpu,
        Self::Disk,
        Self::ProcessUpload,
        Self::ProcessDownload,
        Self::TotalSpeed,
        Self::TodayTraffic,
    ];
    #[must_use]
    pub fn label(self) -> &'static str {
        text(match self {
            Self::Upload => "上传",
            Self::Download => "下载",
            Self::Cpu => "CPU",
            Self::Memory => "内存",
            Self::Gpu => "GPU",
            Self::Disk => "磁盘",
            Self::CpuFrequency => "CPU频率",
            Self::ProcessUpload => "进程上传",
            Self::ProcessDownload => "进程下载",
            Self::TotalSpeed => "总网速",
            Self::TodayTraffic => "今日流量",
        })
    }
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Upload => "upload",
            Self::Download => "download",
            Self::Cpu => "cpu",
            Self::Memory => "memory",
            Self::Gpu => "gpu",
            Self::Disk => "disk",
            Self::CpuFrequency => "cpu-frequency",
            Self::ProcessUpload => "process-upload",
            Self::ProcessDownload => "process-download",
            Self::TotalSpeed => "total-speed",
            Self::TodayTraffic => "today-traffic",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkUnit {
    AutomaticBytes,
    Kibibytes,
    Mibibytes,
    AutomaticBits,
}
impl NetworkUnit {
    pub const ALL: [Self; 4] = [
        Self::AutomaticBytes,
        Self::Kibibytes,
        Self::Mibibytes,
        Self::AutomaticBits,
    ];
    #[must_use]
    pub fn label(self) -> &'static str {
        text(match self {
            Self::AutomaticBytes => "自动字节 (B/KiB/MiB/s)",
            Self::Kibibytes => "KiB/s (1024 字节)",
            Self::Mibibytes => "MiB/s (1024² 字节)",
            Self::AutomaticBits => "自动比特 (bit/kbit/Mbit/s)",
        })
    }
    fn key(self) -> &'static str {
        match self {
            Self::AutomaticBytes => "auto_bytes",
            Self::Kibibytes => "kibibytes",
            Self::Mibibytes => "mibibytes",
            Self::AutomaticBits => "auto_bits",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryUnit {
    Percent,
    Mebibytes,
    Gibibytes,
}
impl MemoryUnit {
    pub const ALL: [Self; 3] = [Self::Percent, Self::Mebibytes, Self::Gibibytes];
    #[must_use]
    pub fn label(self) -> &'static str {
        text(match self {
            Self::Percent => "使用率 (%)",
            Self::Mebibytes => "已用 / 总量 (MiB)",
            Self::Gibibytes => "已用 / 总量 (GiB)",
        })
    }
    fn key(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Mebibytes => "mebibytes",
            Self::Gibibytes => "gibibytes",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplaySettings {
    items: Vec<MonitorItem>,
    network_unit: NetworkUnit,
    memory_unit: MemoryUnit,
    refresh_ms: u32,
    gpu_device: Option<String>,
    disk_device: Option<String>,
    taskbar_target: Option<crate::taskbar_target::TaskbarTargetPreference>,
}

/// Formatted taskbar rows. The taskbar owns native measurement and layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayContent {
    pub(crate) lines: Vec<String>,
    pub(crate) width_hints: Vec<String>,
    pub(crate) items: Vec<DisplayValue>,
    pub(crate) process_parts: Vec<Option<(String, String)>>,
    pub(crate) taskbar_frame: Option<Box<crate::taskbar_appearance::TaskbarFrame>>,
    pub(crate) network_unit: NetworkUnit,
    ranking_area_width: u16,
}
/// A formatted metric with an explicit identity; views never split combined taskbar text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayValue {
    pub item: MonitorItem,
    pub label: String,
    pub value: String,
}
impl DisplayContent {
    /// Adds the desktop history owner's cached local-day total, never performing I/O or sampling.
    #[must_use]
    pub fn with_today_traffic(mut self, bytes: Option<u64>) -> Self {
        for (index, value) in self.items.iter_mut().enumerate() {
            if value.item == MonitorItem::TodayTraffic {
                value.value = bytes.map_or_else(|| text("不可用").into(), today_value);
                self.lines[index] = format!("{}{}", value.label, value.value);
            }
        }
        self
    }
    #[must_use]
    pub fn taskbar_frame(&self) -> Option<&crate::taskbar_appearance::TaskbarFrame> {
        self.taskbar_frame.as_deref()
    }
    /// A separate invisible entry keeps monitor rows and saved item order intact.
    #[must_use]
    pub fn with_ranking_area(mut self, logical_width: u16) -> Self {
        self.ranking_area_width = logical_width.min(500);
        self
    }
    #[must_use]
    pub const fn ranking_area_width(&self) -> u16 {
        self.ranking_area_width
    }
    #[must_use]
    pub fn items(&self) -> &[DisplayValue] {
        &self.items
    }
    #[must_use]
    pub fn item(&self, index: usize) -> Option<MonitorItem> {
        self.items.get(index).map(|value| value.item)
    }
    /// Separate name/label and rate let native drawing reserve the complete numeric column.
    #[must_use]
    pub fn process_parts(&self, index: usize) -> Option<(&str, &str)> {
        self.process_parts
            .get(index)?
            .as_ref()
            .map(|(name, rate)| (name.as_str(), rate.as_str()))
    }
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("    ")
    }
    /// Stable typical maximum labels keep changing readings from moving taskbar buttons.
    #[must_use]
    pub fn width_hints(&self) -> &[String] {
        &self.width_hints
    }
}
#[allow(
    clippy::cast_precision_loss,
    reason = "legacy daily traffic display is approximate above integer KiB"
)]
fn today_value(bytes: u64) -> String {
    let kb = bytes / 1024;
    if kb < 1024 {
        format!("{kb} KB")
    } else if kb < 1_048_576 {
        format!("{:.2} MB", kb as f64 / 1024.0)
    } else if kb < 1_073_741_824 {
        format!("{:.2} GB", kb as f64 / 1_048_576.0)
    } else {
        format!("{:.2} TB", kb as f64 / 1_073_741_824.0)
    }
}
impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            items: vec![
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
            ],
            network_unit: NetworkUnit::Kibibytes,
            memory_unit: MemoryUnit::Percent,
            refresh_ms: 1000,
            gpu_device: None,
            disk_device: None,
            taskbar_target: None,
        }
    }
}
impl DisplaySettings {
    /// # Errors
    /// Rejects an empty/duplicate item choice or interval outside 250–3000 ms.
    pub fn new(
        items: Vec<MonitorItem>,
        network_unit: NetworkUnit,
        memory_unit: MemoryUnit,
        refresh_ms: u32,
    ) -> Result<Self, String> {
        if items.is_empty() {
            return Err(text("请至少选择一个监控项。").into());
        }
        for (index, item) in items.iter().enumerate() {
            if items[..index].contains(item) {
                return Err(crate::localization::format(
                    "监控项“{0}”重复；每项只能显示一次。",
                    &[item.label()],
                ));
            }
        }
        if !(250..=3000).contains(&refresh_ms) {
            return Err(text("刷新间隔必须为 250–3000 毫秒的整数。").into());
        }
        Ok(Self {
            items,
            network_unit,
            memory_unit,
            refresh_ms,
            gpu_device: None,
            disk_device: None,
            taskbar_target: None,
        })
    }
    #[must_use]
    pub fn items(&self) -> &[MonitorItem] {
        &self.items
    }
    /// Changes only the validated bindings, preserving device and formatting preferences.
    /// # Errors
    /// Rejects empty or duplicate monitor item lists.
    pub fn with_items(&self, items: Vec<MonitorItem>) -> Result<Self, String> {
        let validated = Self::new(items, self.network_unit, self.memory_unit, self.refresh_ms)?;
        let mut updated = self.clone();
        updated.items = validated.items;
        Ok(updated)
    }
    #[must_use]
    pub fn with_gpu_device(mut self, device: Option<String>) -> Self {
        self.gpu_device = device;
        self
    }
    #[must_use]
    pub fn gpu_device(&self) -> Option<&str> {
        self.gpu_device.as_deref()
    }
    #[must_use]
    pub fn with_disk_device(mut self, device: Option<String>) -> Self {
        self.disk_device = device;
        self
    }
    #[must_use]
    pub fn disk_device(&self) -> Option<&str> {
        self.disk_device.as_deref()
    }
    #[must_use]
    pub fn with_taskbar_target(
        mut self,
        target: Option<crate::taskbar_target::TaskbarTargetPreference>,
    ) -> Self {
        self.taskbar_target = target;
        self
    }
    /// None is the pre-target default, allowing confirmed retained settings to be promoted.
    #[must_use]
    pub fn taskbar_target(&self) -> Option<&crate::taskbar_target::TaskbarTargetPreference> {
        self.taskbar_target.as_ref()
    }
    #[must_use]
    pub const fn network_unit(&self) -> NetworkUnit {
        self.network_unit
    }
    #[must_use]
    pub const fn memory_unit(&self) -> MemoryUnit {
        self.memory_unit
    }
    #[must_use]
    pub const fn refresh_ms(&self) -> u32 {
        self.refresh_ms
    }
    #[must_use]
    pub fn refresh_interval(&self) -> Duration {
        Duration::from_millis(u64::from(self.refresh_ms))
    }
    #[must_use]
    pub fn content(&self, snapshot: Option<&BaseSnapshot>) -> DisplayContent {
        self.content_for_items(snapshot, &self.items)
    }
    /// Formats a view's concrete metrics from the same shared snapshot and unit preferences.
    #[must_use]
    pub fn content_for_items(
        &self,
        snapshot: Option<&BaseSnapshot>,
        items: &[MonitorItem],
    ) -> DisplayContent {
        let values: Vec<DisplayValue> = items
            .iter()
            .map(|item| DisplayValue {
                item: *item,
                label: format!("{} ", item.label()),
                value: self.item_value(*item, snapshot),
            })
            .collect();
        DisplayContent {
            taskbar_frame: None,
            network_unit: self.network_unit,
            ranking_area_width: 0,
            process_parts: vec![None; items.len()],
            width_hints: items
                .iter()
                .map(|item| {
                    let value = match item {
                        MonitorItem::Upload
                        | MonitorItem::Download
                        | MonitorItem::TotalSpeed
                        | MonitorItem::ProcessUpload
                        | MonitorItem::ProcessDownload => match self.network_unit {
                            NetworkUnit::AutomaticBytes => "9999.9 GiB/s",
                            NetworkUnit::Kibibytes => "9999.9 KiB/s",
                            NetworkUnit::Mibibytes => "9999.9 MiB/s",
                            NetworkUnit::AutomaticBits => "9999.9 Gbit/s",
                        },
                        MonitorItem::Cpu | MonitorItem::Gpu | MonitorItem::Disk => "100.0%",
                        MonitorItem::CpuFrequency => "99.99 GHz",
                        MonitorItem::TodayTraffic => "999.99 TB",
                        MonitorItem::Memory => match self.memory_unit {
                            MemoryUnit::Percent => "100%",
                            MemoryUnit::Mebibytes => "999999/999999 MiB",
                            MemoryUnit::Gibibytes => "999.9/999.9 GiB",
                        },
                    };
                    format!("{} {value}", item.label())
                })
                .collect(),
            lines: values
                .iter()
                .map(|item| format!("{}{}", item.label, item.value))
                .collect(),
            items: values,
        }
    }
    #[must_use]
    pub fn item_value(&self, item: MonitorItem, snapshot: Option<&BaseSnapshot>) -> String {
        match item {
            MonitorItem::TotalSpeed => match snapshot.map(|s| &s.network) {
                Some(Reading::Available(rate)) => rate.total_bytes_per_second().map_or_else(
                    || text("不可用").into(),
                    |bytes| self.network_unit.format(bytes),
                ),
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::TodayTraffic
            | MonitorItem::ProcessUpload
            | MonitorItem::ProcessDownload => text("不可用").into(),
            MonitorItem::Upload | MonitorItem::Download => match snapshot.map(|s| &s.network) {
                Some(Reading::Available(rate)) => {
                    self.network_unit.format(if item == MonitorItem::Upload {
                        rate.upload_bytes_per_second
                    } else {
                        rate.download_bytes_per_second
                    })
                }
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::Cpu => match snapshot.map(|s| &s.cpu_percent) {
                Some(Reading::Available(value)) => format!("{value:.1}%"),
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::Gpu => match snapshot.map(|s| &s.gpu.percent) {
                Some(Reading::Available(value)) => format!("{value:.1}%"),
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::Disk => match snapshot.map(|s| &s.disk.percent) {
                Some(Reading::Available(value)) => format!("{value:.0}%"),
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::CpuFrequency => match snapshot.map(|s| &s.cpu_frequency_ghz) {
                Some(Reading::Available(value)) => format!("{value:.2} GHz"),
                Some(Reading::Unavailable(_)) => text("不可用").into(),
                _ => text("采样中").into(),
            },
            MonitorItem::Memory => match snapshot.map(|s| s.memory) {
                Some(MemoryReading::Available {
                    used_bytes,
                    total_bytes,
                }) if total_bytes > 0 => self.memory_unit.format(used_bytes, total_bytes),
                _ => text("不可用").into(),
            },
        }
    }

    #[must_use]
    pub fn content_with_processes(
        &self,
        snapshot: Option<&BaseSnapshot>,
        ranking: &ProcessRanking,
        show_name: bool,
    ) -> DisplayContent {
        let mut content = self.content(snapshot);
        for (index, item) in self.items.iter().enumerate() {
            let direction = match item {
                MonitorItem::ProcessUpload => Direction::Upload,
                MonitorItem::ProcessDownload => Direction::Download,
                _ => continue,
            };
            let top = ranking.top(direction);
            let name = if show_name {
                top.first().map_or("-", |row| row.identity.name.as_str())
            } else {
                ""
            };
            let label = format!("{} {name}", item.label()).trim_end().to_owned();
            let rate = match ranking.state() {
                CaptureState::Available => self
                    .network_unit
                    .format(top.first().map_or(0.0, |row| row.rate(direction))),
                CaptureState::Interrupted => text("采样中断").into(),
                CaptureState::Starting => text("采样中").into(),
                CaptureState::Idle => text("未启用").into(),
                CaptureState::Failed => text("不可用").into(),
            };
            content.lines[index] = format!("{label} {rate}");
            content.items[index].label = format!("{label} ");
            content.items[index].value.clone_from(&rate);
            content.width_hints[index] =
                format!("{} {} 9999.9 Gbit/s", item.label(), text("进程名称进程名"));
            content.process_parts[index] = Some((label, rate));
        }
        content
    }
}

impl NetworkUnit {
    #[must_use]
    pub fn format(self, bytes: f64) -> String {
        match self {
            Self::Kibibytes => format!("{:.1} KiB/s", bytes / 1024.0),
            Self::Mibibytes => format!("{:.1} MiB/s", bytes / 1_048_576.0),
            Self::AutomaticBytes => scaled(bytes, 1024.0, ["B/s", "KiB/s", "MiB/s", "GiB/s"]),
            Self::AutomaticBits => {
                scaled(bytes * 8.0, 1000.0, ["bit/s", "kbit/s", "Mbit/s", "Gbit/s"])
            }
        }
    }
}
fn scaled(mut value: f64, base: f64, units: [&str; 4]) -> String {
    let mut index = 0;
    while value >= base && index < units.len() - 1 {
        value /= base;
        index += 1;
    }
    format!("{value:.1} {}", units[index])
}
impl MemoryUnit {
    #[allow(
        clippy::cast_precision_loss,
        reason = "memory sizes are approximate display values"
    )]
    fn format(self, used: u64, total: u64) -> String {
        match self {
            Self::Percent => format!("{}%", used.saturating_mul(100) / total),
            Self::Mebibytes => format!("{}/{} MiB", used / 1_048_576, total / 1_048_576),
            Self::Gibibytes => format!(
                "{:.1}/{:.1} GiB",
                used as f64 / 1_073_741_824.0,
                total as f64 / 1_073_741_824.0
            ),
        }
    }
}

pub struct LoadedSettings {
    pub settings: DisplaySettings,
    pub used_defaults: bool,
}

#[derive(Debug)]
pub struct SettingsError {
    pub windows_error: Option<i32>,
    message: String,
}
impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(formatter)
    }
}
impl std::error::Error for SettingsError {}

pub struct SettingsStore {
    path: PathBuf,
}
impl SettingsStore {
    #[must_use]
    pub fn new(data: &UserData) -> Self {
        Self {
            path: data.root().join("display-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Reports the full configuration path and the read, version or validation error.
    pub fn load(&self) -> Result<LoadedSettings, SettingsError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadedSettings {
                    settings: DisplaySettings::default(),
                    used_defaults: true,
                });
            }
            Err(error) => return Err(self.io_error("读取", &error)),
        };
        Self::decode(&bytes)
            .map(|settings| LoadedSettings {
                settings,
                used_defaults: false,
            })
            .map_err(|error| SettingsError {
                windows_error: None,
                message: format!("{}：{error}", self.path.display()),
            })
    }
    fn decode(bytes: &[u8]) -> Result<DisplaySettings, String> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if value["version"].as_u64() != Some(1) {
            return Err(text("不支持的显示设置版本。").into());
        }
        let items = value["items"]
            .as_array()
            .ok_or(text("缺少监控项列表。"))?
            .iter()
            .map(|value| {
                MonitorItem::ALL
                    .into_iter()
                    .find(|item| Some(item.key()) == value.as_str())
                    .ok_or_else(|| text("无法识别监控项。").to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let network = NetworkUnit::ALL
            .into_iter()
            .find(|unit| Some(unit.key()) == value["network_unit"].as_str())
            .ok_or(text("无法识别网速单位。"))?;
        let memory = MemoryUnit::ALL
            .into_iter()
            .find(|unit| Some(unit.key()) == value["memory_unit"].as_str())
            .ok_or(text("无法识别内存单位。"))?;
        let refresh = value["refresh_ms"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(text("刷新间隔必须为整数。"))?;
        let gpu_device = match &value["gpu_device"] {
            Value::Null => None,
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            _ => return Err(text("无法识别 GPU 设备选择。").into()),
        };
        let disk_device = match &value["disk_device"] {
            Value::Null => None,
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            _ => return Err(text("无法识别磁盘设备选择。").into()),
        };
        let target: Option<crate::taskbar_target::TaskbarTargetPreference> =
            serde_json::from_value(value["taskbar_target"].clone()).map_err(|e| e.to_string())?;
        if let Some(target) = &target {
            target.validate()?;
        }
        DisplaySettings::new(items, network, memory, refresh).map(|s| {
            s.with_gpu_device(gpu_device)
                .with_disk_device(disk_device)
                .with_taskbar_target(target)
        })
    }
    /// Replaces only this feature's file after the complete new document has been written.
    /// # Errors
    /// Reports the destination path and OS reason. Failed writes do not report success.
    pub fn save(&self, settings: &DisplaySettings) -> Result<(), SettingsError> {
        if let Some(target) = &settings.taskbar_target {
            target.validate().map_err(|message| SettingsError {
                windows_error: None,
                message,
            })?;
        }
        let value = json!({"version": 1, "items": settings.items.iter().map(|i| i.key()).collect::<Vec<_>>(), "network_unit": settings.network_unit.key(), "memory_unit": settings.memory_unit.key(), "refresh_ms": settings.refresh_ms, "gpu_device": settings.gpu_device, "disk_device": settings.disk_device, "taskbar_target":settings.taskbar_target});
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut temporary_created = false;
        let result = (|| -> io::Result<()> {
            let bytes = serde_json::to_vec_pretty(&value)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            temporary_created = true;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            if temporary_created {
                let _ = fs::remove_file(&temporary);
            }
            return Err(self.io_error("保存", &error));
        }
        Ok(())
    }
    fn io_error(&self, operation: &str, error: &io::Error) -> SettingsError {
        SettingsError {
            windows_error: error.raw_os_error(),
            message: format!("无法{operation} {}：{error}", self.path.display()),
        }
    }
}
