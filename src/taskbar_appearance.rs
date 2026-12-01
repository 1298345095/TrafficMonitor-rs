//! Taskbar-only user appearance. Generic display units and device choices stay independent.
use crate::{
    display_settings::{DisplayContent, MonitorItem, NetworkUnit},
    localization as l10n,
    monitor::{BaseSnapshot, MemoryReading, Reading},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
mod import;
pub(crate) use import::import_candidate;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskbarFont {
    pub face: String,
    pub points: u16,
    pub style: u8,
}
impl Default for TaskbarFont {
    fn default() -> Self {
        Self {
            face: "Segoe UI".into(),
            points: 9,
            style: 0,
        }
    }
}
impl TaskbarFont {
    #[must_use]
    pub fn height(&self, dpi: u32) -> i32 {
        -((i32::from(self.points) * i32::try_from(dpi).unwrap_or(96) + 36) / 72).max(1)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colors {
    pub items: [[u32; 2]; 11],
    pub per_item: bool,
    pub background: u32,
    pub transparent: u32,
    pub graph: u32,
}
impl Default for Colors {
    fn default() -> Self {
        Self {
            items: [[0, 0]; 11],
            per_item: false,
            background: 0xff_ff_ff,
            transparent: 0xff_ff_ff,
            graph: 0xa5_a5_a5,
        }
    }
}
impl Colors {
    /// The background is keyed out while text and graphs remain opaque.
    #[must_use]
    pub const fn is_background_transparent(&self) -> bool {
        self.background == self.transparent
    }

    pub fn set_background_transparent(&mut self, enabled: bool) {
        if enabled {
            self.transparent = self.background;
        } else if self.is_background_transparent() {
            // Keep the persisted color pair compatible with the original INI model.
            // The renderer disables color keying for an opaque background.
            const OPAQUE_COLOR_KEY: u32 = 0xff_00_ff;
            self.transparent = if self.background == OPAQUE_COLOR_KEY {
                OPAQUE_COLOR_KEY ^ 1
            } else {
                OPAQUE_COLOR_KEY
            };
        }
    }

    /// Editing the background retains the user's transparency choice.
    pub fn set_background(&mut self, color: u32) {
        let transparent = self.is_background_transparent();
        self.background = color;
        self.set_background_transparent(transparent);
    }

    fn readable(&self) -> bool {
        self.items
            .iter()
            .flatten()
            .any(|color| *color != self.background)
    }
    #[must_use]
    pub fn for_item(&self, item: MonitorItem) -> [u32; 2] {
        if self.per_item {
            self.items[item_index(item)]
        } else {
            [self.items[0][0]; 2]
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAppearance {
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub version: u32,
    pub font: TaskbarFont,
    pub colors: Colors,
    pub items: [ItemAppearance; 11],
    pub format: FormatSettings,
    pub graph: GraphSettings,
    pub layout: TaskbarLayout,
    pub presets: [Colors; 4],
    pub selected_preset: u8,
    pub follow_system: bool,
    pub dark_preset: u8,
    pub light_preset: u8,
    pub auto_save_preset: bool,
    pub graph_follow_system: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            version: 1,
            font: TaskbarFont::default(),
            colors: Colors::default(),
            items: std::array::from_fn(|_| ItemAppearance::default()),
            format: FormatSettings::default(),
            graph: GraphSettings::default(),
            layout: TaskbarLayout::default(),
            presets: default_presets(),
            selected_preset: 3,
            follow_system: false,
            dark_preset: 0,
            light_preset: 3,
            auto_save_preset: false,
            graph_follow_system: false,
        }
    }
}
fn item_index(item: MonitorItem) -> usize {
    MonitorItem::ALL
        .iter()
        .position(|candidate| *candidate == item)
        .unwrap_or(0)
}
impl Appearance {
    /// Expands the shipped nine-item format without changing any existing native slot.
    pub(crate) fn from_json(mut value: serde_json::Value) -> io::Result<Self> {
        fn extend(value: &mut serde_json::Value, defaults: &serde_json::Value) {
            if let Some(items) = value.as_array_mut().filter(|items| items.len() == 9) {
                items.extend_from_slice(&defaults.as_array().expect("serialized fixed array")[9..]);
            }
        }
        let defaults = serde_json::to_value(Self::default())?;
        if let Some(items) = value.get_mut("items") {
            extend(items, &defaults["items"]);
        }
        if let Some(items) = value
            .get_mut("colors")
            .and_then(|colors| colors.get_mut("items"))
        {
            extend(items, &defaults["colors"]["items"]);
        }
        if let Some(presets) = value
            .get_mut("presets")
            .and_then(serde_json::Value::as_array_mut)
        {
            for (index, preset) in presets.iter_mut().enumerate().take(4) {
                if let Some(items) = preset.get_mut("items") {
                    extend(items, &defaults["presets"][index]["items"]);
                }
            }
        }
        Ok(serde_json::from_value(value)?)
    }
    /// Applies only the reference preset's color fields.
    /// # Errors
    /// An invalid or unreadable preset leaves all current preferences intact.
    pub fn apply_preset(&mut self, index: usize) -> io::Result<()> {
        let palette = self
            .presets
            .get(index)
            .filter(|colors| colors.readable())
            .ok_or_else(|| io::Error::other(l10n::text("ui.invalid_color_preset")))?;
        self.colors = palette.clone();
        self.selected_preset = u8::try_from(index).unwrap_or(0);
        Ok(())
    }
    #[must_use]
    pub fn resolved_colors(&self, theme: ThemeState) -> Colors {
        let mut colors = if self.follow_system {
            let preset = &self.presets[usize::from(if theme.light {
                self.light_preset
            } else {
                self.dark_preset
            })
            .min(3)];
            if preset.readable() {
                preset.clone()
            } else {
                self.colors.clone()
            }
        } else {
            self.colors.clone()
        };
        if self.graph_follow_system {
            colors.graph = accent_graph(theme.accent, if theme.light { 0.7 } else { 0.4 });
        }
        colors
    }
    #[must_use]
    pub fn item_mut(&mut self, item: MonitorItem) -> &mut ItemAppearance {
        &mut self.items[item_index(item)]
    }
    #[must_use]
    pub fn label(&self, item: MonitorItem) -> String {
        self.items[item_index(item)]
            .label
            .clone()
            .unwrap_or_else(|| format!("{} ", item.label()))
    }
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one projection derives taskbar text and graph validity from the same concrete snapshot"
    )]
    pub fn content(
        &self,
        mut content: DisplayContent,
        snapshot: Option<&BaseSnapshot>,
        observation: u64,
        theme: ThemeState,
    ) -> DisplayContent {
        for (index, value) in content.items.iter_mut().enumerate() {
            if self.items[item_index(value.item)].label.is_some() {
                value.label = self.label(value.item);
            }
            if matches!(
                value.item,
                MonitorItem::Upload | MonitorItem::Download | MonitorItem::TotalSpeed
            ) {
                if let Some(Reading::Available(rate)) = snapshot.map(|s| &s.network) {
                    let bytes = if value.item == MonitorItem::TotalSpeed {
                        rate.total_bytes_per_second()
                    } else if value.item == MonitorItem::Upload {
                        Some(rate.upload_bytes_per_second)
                    } else {
                        Some(rate.download_bytes_per_second)
                    };
                    if let Some(bytes) = bytes {
                        value.value = self.format.speed.map_or_else(
                            || {
                                self.format
                                    .native_network_value(content.network_unit, bytes)
                            },
                            |unit| self.format.network_value(unit, bytes),
                        );
                    }
                }
            }
            if value.item == MonitorItem::Memory && self.format.memory != MemoryFormat::Inherit {
                if let Some(MemoryReading::Available { used_bytes, total_bytes }) = snapshot.map(|snapshot| snapshot.memory).filter(|memory| matches!(memory, MemoryReading::Available { total_bytes, .. } if *total_bytes > 0)) {
                    value.value = match self.format.memory { MemoryFormat::Percent => format!("{}%", used_bytes.saturating_mul(100)/total_bytes), MemoryFormat::Used => size_value(used_bytes,self.format.space), MemoryFormat::Available => size_value(total_bytes.saturating_sub(used_bytes),self.format.space), MemoryFormat::Inherit => value.value.clone() };
                }
            }
            if value.value.ends_with('%') {
                value.value = format!(
                    "{}{}",
                    value.value.trim_end_matches('%').trim_end(),
                    if self.format.hide_percent {
                        ""
                    } else if self.format.space {
                        " %"
                    } else {
                        "%"
                    }
                );
            }
            content.lines[index] = format!("{}{}", value.label, value.value);
            content.width_hints[index] = if content.process_parts[index].is_some() {
                format!(
                    "{} {} {} Gbit/s",
                    self.items[item_index(value.item)]
                        .label
                        .as_deref()
                        .unwrap_or(value.item.label()),
                    l10n::text("ui.process_name"),
                    "8".repeat(usize::from(self.layout.digits))
                )
            } else {
                format!(
                    "{}{} {}",
                    value.label,
                    "8".repeat(usize::from(self.layout.digits)),
                    value.value.split_once(' ').map_or("", |(_, unit)| unit)
                )
            };
            if let Some(parts) = &mut content.process_parts[index] {
                *parts = (value.label.clone(), value.value.clone());
            }
        }
        let mut values = [None; 11];
        if let Some(snapshot) = snapshot {
            if self.graph.network {
                if let Reading::Available(rate) = snapshot.network {
                    let maximum = f64::from(self.graph.network_max)
                        * if self.graph.network_mib {
                            1_048_576.0
                        } else {
                            1024.0
                        };
                    values[item_index(MonitorItem::Upload)] =
                        ratio(rate.upload_bytes_per_second / maximum * 100.0);
                    values[item_index(MonitorItem::Download)] =
                        ratio(rate.download_bytes_per_second / maximum * 100.0);
                    values[item_index(MonitorItem::TotalSpeed)] = rate
                        .total_bytes_per_second()
                        .and_then(|bytes| ratio(bytes / maximum * 100.0));
                }
            }
            if self.graph.utilization {
                for (item, reading) in [
                    (MonitorItem::Cpu, &snapshot.cpu_percent),
                    (MonitorItem::Gpu, &snapshot.gpu.percent),
                    (MonitorItem::Disk, &snapshot.disk.percent),
                ] {
                    if let Reading::Available(percent) = reading {
                        values[item_index(item)] = ratio(*percent);
                    }
                }
                if let MemoryReading::Available {
                    used_bytes,
                    total_bytes,
                } = snapshot.memory
                {
                    if total_bytes > 0 {
                        values[item_index(MonitorItem::Memory)] =
                            memory_ratio(used_bytes, total_bytes);
                    }
                }
            }
        }
        content.taskbar_frame = Some(Box::new(TaskbarFrame {
            appearance: self.clone(),
            observation,
            theme,
            values,
        }));
        content
    }
    /// # Errors
    /// Reports invalid native appearance values without changing persisted choices.
    pub fn validate(&self) -> io::Result<()> {
        if self.version != 1
            || !(3..=7).contains(&self.layout.digits)
            || self.layout.item_space > 32
            || !(-10..=10).contains(&self.layout.vertical_margin)
            || !(-32..=32).contains(&self.layout.offset_left)
            || !(-32..=32).contains(&self.layout.offset_top)
            || [self.selected_preset, self.dark_preset, self.light_preset]
                .into_iter()
                .any(|index| index > 3)
            || !(1..=1024).contains(&self.graph.network_max)
            || !(5..=72).contains(&self.font.points)
            || self.font.style > 15
            || self.font.face.is_empty()
            || self.font.face.encode_utf16().count() > 31
            || self.font.face.contains('\0')
            || self.items.iter().any(|item| {
                item.label.as_ref().is_some_and(|label| {
                    label.contains('\0') || label.encode_utf16().count() > 1024
                })
            })
            || std::iter::once(&self.colors)
                .chain(&self.presets)
                .any(|palette| {
                    palette
                        .items
                        .iter()
                        .flatten()
                        .chain([&palette.background, &palette.transparent, &palette.graph])
                        .any(|color| *color > 0xff_ff_ff)
                })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                l10n::text("ui.invalid_taskbar_font_colors_labels_layout_or_graph_range"),
            ));
        }
        Ok(())
    }
}

fn default_presets() -> [Colors; 4] {
    std::array::from_fn(|index| {
        let light = index >= 2;
        let mut colors = Colors {
            items: [[if light { 0 } else { 0xff_ff_ff }; 2]; 11],
            per_item: index == 1 || index == 2,
            background: if light { 0xd3_d2_d2 } else { 0 },
            transparent: if light { 0xd3_d2_d2 } else { 0 },
            graph: if light { 0xa5_a5_a5 } else { 0x5a_5a_5a },
        };
        if colors.per_item {
            let labels = if light {
                [
                    31957, 2_533_120, 13_857_281, 14_354_551, 31957, 1_145_775, 4_328_380, 31957,
                    2_533_120,
                ]
            } else {
                [
                    4_574_711, 5_107_653, 16_632_499, 16_494_036, 4_574_711, 14_601_983,
                    16_760_992, 4_574_711, 5_107_653,
                ]
            };
            for (i, label) in labels.into_iter().enumerate() {
                colors.items[i][0] = label;
            }
            if !light {
                colors.items[6][1] = 10_221_779;
            }
            colors.items[item_index(MonitorItem::TotalSpeed)] = [
                if light { 167_504 } else { 13_425_662 },
                if light { 0 } else { 0xff_ff_ff },
            ];
            colors.items[item_index(MonitorItem::TodayTraffic)] =
                [if light { 31_957 } else { 4_574_711 }; 2];
        }
        colors
    })
}
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "bounded RGB channels are rounded into a COLORREF"
)]
fn accent_graph(color: u32, lightness: f64) -> u32 {
    let rgb = [
        f64::from(color & 255) / 255.0,
        f64::from((color >> 8) & 255) / 255.0,
        f64::from((color >> 16) & 255) / 255.0,
    ];
    let max = rgb.into_iter().fold(0.0, f64::max);
    let min = rgb.into_iter().fold(1.0, f64::min);
    let delta = max - min;
    let old_light = max.midpoint(min);
    let saturation = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * old_light - 1.0).abs())
    };
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let offset = lightness - chroma / 2.0;
    let channel = |component: f64| {
        ((if delta == 0.0 {
            lightness
        } else {
            (component - min) / delta * chroma + offset
        }) * 255.0)
            .round() as u32
    };
    channel(rgb[0]) | channel(rgb[1]) << 8 | channel(rgb[2]) << 16
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedUnit {
    AutoBytes,
    KiBBytes,
    MiBBytes,
    AutoBits1024,
    KiBBits,
    MiBBits,
    AutoBits1000,
}
impl SpeedUnit {
    pub const ALL: [Self; 7] = [
        Self::AutoBytes,
        Self::KiBBytes,
        Self::MiBBytes,
        Self::AutoBits1024,
        Self::KiBBits,
        Self::MiBBits,
        Self::AutoBits1000,
    ];
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent user formatting checkboxes can be combined"
)]
pub struct FormatSettings {
    pub speed: Option<SpeedUnit>,
    pub short: bool,
    pub hide_unit: bool,
    pub hide_percent: bool,
    pub space: bool,
    pub memory: MemoryFormat,
}
impl Default for FormatSettings {
    fn default() -> Self {
        Self {
            speed: None,
            short: false,
            hide_unit: false,
            hide_percent: false,
            space: true,
            memory: MemoryFormat::Inherit,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryFormat {
    #[default]
    Inherit,
    Percent,
    Used,
    Available,
}
#[allow(
    clippy::cast_precision_loss,
    reason = "memory sizes are approximate display values"
)]
fn size_value(bytes: u64, space: bool) -> String {
    let (divisor, unit, digits) = if bytes < 10_240 {
        (1024.0, "KB", 2)
    } else if bytes < 1_048_576 {
        (1024.0, "KB", 1)
    } else if bytes < 1_073_741_824 {
        (1_048_576.0, "MB", 2)
    } else if bytes < 1_099_511_627_776 {
        (1_073_741_824.0, "GB", 2)
    } else {
        (1_099_511_627_776.0, "TB", 2)
    };
    format!(
        "{:.*}{}{unit}",
        digits,
        bytes as f64 / divisor,
        if space { " " } else { "" }
    )
}
impl FormatSettings {
    #[must_use]
    pub fn native_network_value(&self, unit: NetworkUnit, bytes: f64) -> String {
        let formatted = unit.format(bytes);
        let (number, suffix) = formatted.split_once(' ').unwrap_or((&formatted, ""));
        let number = if self.short {
            number.parse::<f64>().map_or_else(
                |_| number.to_owned(),
                |number| {
                    if number >= 10.0 {
                        format!("{number:.0}")
                    } else {
                        format!("{number:.1}")
                    }
                },
            )
        } else {
            number.to_owned()
        };
        if self.hide_unit && matches!(unit, NetworkUnit::Kibibytes | NetworkUnit::Mibibytes) {
            return number;
        }
        format!("{number}{}{suffix}", if self.space { " " } else { "" })
    }
    #[must_use]
    pub fn network_value(&self, unit: SpeedUnit, bytes: f64) -> String {
        if unit == SpeedUnit::AutoBits1000 {
            return self.native_network_value(NetworkUnit::AutomaticBits, bytes);
        }
        let bits = matches!(
            unit,
            SpeedUnit::AutoBits1024 | SpeedUnit::KiBBits | SpeedUnit::MiBBits
        );
        let value = if bits { bytes * 8.0 } else { bytes };
        let fixed = !matches!(unit, SpeedUnit::AutoBytes | SpeedUnit::AutoBits1024);
        let (divisor, prefix, decimals) =
            if matches!(unit, SpeedUnit::MiBBytes | SpeedUnit::MiBBits) {
                (1_048_576.0, "M", if self.short { 1 } else { 2 })
            } else if fixed || value < 1_024_000.0 {
                (
                    1024.0,
                    "K",
                    if value < 10_240.0 {
                        if self.short { 1 } else { 2 }
                    } else {
                        usize::from(!self.short)
                    },
                )
            } else if value < 1_048_576_000.0 {
                (1_048_576.0, "M", if self.short { 1 } else { 2 })
            } else {
                (1_073_741_824.0, "G", 2)
            };
        let number = format!("{:.*}", decimals, value / divisor);
        if fixed && self.hide_unit {
            return number;
        }
        let suffix = if self.short && !bits {
            ""
        } else if bits {
            "b"
        } else {
            "B"
        };
        format!(
            "{number}{}{prefix}{suffix}/s",
            if self.space && !self.hide_unit {
                " "
            } else {
                ""
            }
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent graph visibility, style and range choices"
)]
pub struct GraphSettings {
    pub utilization: bool,
    pub network: bool,
    pub scrolling: bool,
    pub dashed_box: bool,
    pub network_max: u16,
    pub network_mib: bool,
}
impl Default for GraphSettings {
    fn default() -> Self {
        Self {
            utilization: false,
            network: false,
            scrolling: false,
            dashed_box: false,
            network_max: 1024,
            network_mib: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeState {
    pub light: bool,
    pub accent: u32,
}
impl Default for ThemeState {
    fn default() -> Self {
        Self {
            light: true,
            accent: 0xd7_78_00,
        }
    }
}
impl ThemeState {
    #[must_use]
    #[allow(
        unsafe_code,
        reason = "read-only current-user theme DWORDs into initialized stack buffers"
    )]
    pub fn read() -> Self {
        use windows::{
            Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            core::w,
        };
        let mut light = 1_u32;
        let mut accent = 0xff_00_78_d7_u32;
        let mut bytes = 4_u32;
        // SAFETY: both outputs are initialized DWORDs, with exact buffer sizes and static key names.
        unsafe {
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut light).cast()),
                Some(&raw mut bytes),
            );
            bytes = 4;
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\DWM"),
                w!("ColorizationColor"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut accent).cast()),
                Some(&raw mut bytes),
            );
        }
        Self {
            light: light != 0,
            accent: ((accent >> 16) & 255) | (accent & 0xff00) | ((accent & 255) << 16),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarFrame {
    pub appearance: Appearance,
    pub observation: u64,
    pub theme: ThemeState,
    values: [Option<u16>; 11],
}
impl TaskbarFrame {
    #[must_use]
    pub fn value(&self, item: MonitorItem) -> Option<u16> {
        self.values[item_index(item)]
    }
}
#[derive(Clone, Debug, Default)]
pub struct GraphHistory {
    last: Option<u64>,
    scale: Option<(u16, bool)>,
    samples: std::collections::VecDeque<[Option<u16>; 11]>,
}
impl GraphHistory {
    pub fn observe(&mut self, frame: &TaskbarFrame) {
        let scale = (
            frame.appearance.graph.network_max,
            frame.appearance.graph.network_mib,
        );
        if self.scale != Some(scale) {
            self.samples.clear();
            self.last = None;
            self.scale = Some(scale);
        }
        // A stale/invalid projection may replace the current publication's value with a gap.
        // Updating that bucket never manufactures another observation on repaint/settings changes.
        if self.last == Some(frame.observation) {
            if let Some(last) = self.samples.back_mut() {
                *last = frame.values;
            }
            return;
        }
        self.last = Some(frame.observation);
        self.samples.push_back(frame.values);
        if self.samples.len() > 512 {
            self.samples.pop_front();
        }
    }
    #[must_use]
    pub fn series(&self, item: MonitorItem) -> Vec<Option<u16>> {
        self.samples
            .iter()
            .map(|sample| sample[item_index(item)])
            .collect()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarLayout {
    pub horizontal: bool,
    pub right_align: bool,
    pub digits: u8,
    pub item_space: u8,
    pub vertical_margin: i8,
    pub offset_left: i8,
    pub offset_top: i8,
}
impl Default for TaskbarLayout {
    fn default() -> Self {
        Self {
            horizontal: false,
            right_align: true,
            digits: 5,
            item_space: 8,
            vertical_margin: 0,
            offset_left: 0,
            offset_top: 0,
        }
    }
}
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "finite clamped percentage is at most 10000 basis points"
)]
fn ratio(percent: f64) -> Option<u16> {
    (percent.is_finite() && percent >= 0.0).then(|| (percent.min(100.0) * 100.0).round() as u16)
}
#[allow(
    clippy::cast_precision_loss,
    reason = "graph is approximate and bounded to native pixels"
)]
fn memory_ratio(used: u64, total: u64) -> Option<u16> {
    ratio(used as f64 / total as f64 * 100.0)
}
pub struct AppearanceStore {
    path: PathBuf,
}
impl AppearanceStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("taskbar-appearance.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Existing malformed or unreadable settings are retained and their path is reported.
    pub fn load(&self) -> io::Result<Appearance> {
        let load = || {
            let bytes = match fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(Appearance::default());
                }
                Err(error) => return Err(error),
            };
            let value = Appearance::from_json(serde_json::from_slice(&bytes)?)?;
            value.validate()?;
            Ok(value)
        };
        load().map_err(|error| crate::history::at_path(&self.path, error))
    }
    /// # Errors
    /// A failed validation/write/flush/replace keeps the previous settings file intact.
    pub fn save(&self, value: &Appearance) -> io::Result<()> {
        value
            .validate()
            .map_err(|error| crate::history::at_path(&self.path, error))?;
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(value)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            if created {
                let _ = fs::remove_file(&temporary);
            }
            return Err(crate::history::at_path(&self.path, error));
        }
        Ok(())
    }
}
