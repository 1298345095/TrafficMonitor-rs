//! Validated display choices and their unit semantics.
use crate::{localization::text, monitor::CpuUsageMethod};
use smallvec::{SmallVec, smallvec};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeTaskbarPosition {
    #[default]
    Left,
    BeforeNotificationArea,
}

impl NativeTaskbarPosition {
    pub const ALL: [Self; 2] = [Self::Left, Self::BeforeNotificationArea];

    #[must_use]
    pub fn label(self) -> &'static str {
        text(match self {
            Self::Left => "ui.taskbar_position_left",
            Self::BeforeNotificationArea => "ui.taskbar_position_before_notification_area",
        })
    }
}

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
            Self::Upload => "ui.upload",
            Self::Download => "ui.download",
            Self::Cpu => "ui.cpu",
            Self::Memory => "ui.memory",
            Self::Gpu => "GPU",
            Self::Disk => "ui.disk_2",
            Self::CpuFrequency => "ui.cpu_freq",
            Self::ProcessUpload => "ui.process_upload",
            Self::ProcessDownload => "ui.process_download",
            Self::TotalSpeed => "ui.total_speed",
            Self::TodayTraffic => "ui.today_s_traffic",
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

/// Ordered built-in monitor items, stored inline for the complete supported set.
pub type MonitorItems = SmallVec<[MonitorItem; MonitorItem::ALL.len()]>;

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
            Self::AutomaticBytes => "ui.automatic_bytes_b_kib_mib_s",
            Self::Kibibytes => "ui.kib_s_1024_bytes",
            Self::Mibibytes => "ui.mib_s_1024_bytes",
            Self::AutomaticBits => "ui.automatic_bits_bit_kbit_mbit_s",
        })
    }
    pub(super) fn key(self) -> &'static str {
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
            Self::Percent => "ui.usage",
            Self::Mebibytes => "ui.used_total_mib",
            Self::Gibibytes => "ui.used_total_gib",
        })
    }
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Mebibytes => "mebibytes",
            Self::Gibibytes => "gibibytes",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplaySettings {
    items: MonitorItems,
    network_unit: NetworkUnit,
    memory_unit: MemoryUnit,
    refresh_ms: u32,
    cpu_usage_method: CpuUsageMethod,
    gpu_device: Option<String>,
    disk_device: Option<String>,
    taskbar_target: Option<crate::taskbar_target::TaskbarTargetPreference>,
    native_taskbar_position: NativeTaskbarPosition,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            items: smallvec![
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
            ],
            network_unit: NetworkUnit::Kibibytes,
            memory_unit: MemoryUnit::Percent,
            refresh_ms: 1000,
            cpu_usage_method: CpuUsageMethod::default(),
            gpu_device: None,
            disk_device: None,
            taskbar_target: None,
            native_taskbar_position: NativeTaskbarPosition::default(),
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
        Self::default().with_display_options(items, network_unit, memory_unit, refresh_ms)
    }
    pub(crate) fn with_display_options(
        self,
        items: Vec<MonitorItem>,
        network_unit: NetworkUnit,
        memory_unit: MemoryUnit,
        refresh_ms: u32,
    ) -> Result<Self, String> {
        if items.is_empty() {
            return Err(text("ui.select_at_least_one_monitoring_item").into());
        }
        for (index, item) in items.iter().enumerate() {
            if items[..index].contains(item) {
                return Err(crate::localization::format(
                    "ui.monitoring_item_is_duplicated_each_item_can_appear_only_once",
                    &[item.label()],
                ));
            }
        }
        if !(250..=3000).contains(&refresh_ms) {
            return Err(text("ui.the_interval_must_be_an_integer_from_250_to_3000_ms").into());
        }
        Ok(Self {
            items: items.into_iter().collect(),
            network_unit,
            memory_unit,
            refresh_ms,
            ..self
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
        self.clone().with_display_options(
            items,
            self.network_unit,
            self.memory_unit,
            self.refresh_ms,
        )
    }
    #[must_use]
    pub fn with_gpu_device(mut self, device: Option<String>) -> Self {
        self.gpu_device = device;
        self
    }
    #[must_use]
    pub fn with_cpu_usage_method(mut self, method: CpuUsageMethod) -> Self {
        self.cpu_usage_method = method;
        self
    }
    #[must_use]
    pub const fn cpu_usage_method(&self) -> CpuUsageMethod {
        self.cpu_usage_method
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
    pub fn with_native_taskbar_position(mut self, position: NativeTaskbarPosition) -> Self {
        self.native_taskbar_position = position;
        self
    }
    #[must_use]
    pub const fn native_taskbar_position(&self) -> NativeTaskbarPosition {
        self.native_taskbar_position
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
    pub(crate) fn format(self, used: u64, total: u64) -> String {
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
