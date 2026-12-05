//! Pure snapshot-to-view projection shared by the taskbar, floating view and skins.
//! Settings stores and native controls only consume this owned rendering contract.
use crate::{
    display_settings::{MonitorItem, NetworkUnit},
    localization::text,
};

mod appearance;
mod graphs;
mod metrics;

pub use graphs::{GraphHistory, TaskbarFrame};

/// Formatted taskbar rows. The taskbar owns native measurement and layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayContent {
    lines: Vec<String>,
    width_hints: Vec<String>,
    items: Vec<DisplayValue>,
    process_parts: Vec<Option<(String, String)>>,
    taskbar_frame: Option<Box<TaskbarFrame>>,
    network_unit: NetworkUnit,
    ranking_area_width: u16,
    native_taskbar_position: crate::display_settings::NativeTaskbarPosition,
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
        self.edit_rows(|row| {
            if row.value.item == MonitorItem::TodayTraffic {
                row.value.value = bytes.map_or_else(|| text("ui.unavailable").into(), today_value);
            }
        });
        self
    }
    #[must_use]
    pub fn taskbar_frame(&self) -> Option<&TaskbarFrame> {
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
    pub fn with_native_taskbar_position(
        mut self,
        position: crate::display_settings::NativeTaskbarPosition,
    ) -> Self {
        self.native_taskbar_position = position;
        self
    }
    #[must_use]
    pub const fn native_taskbar_position(&self) -> crate::display_settings::NativeTaskbarPosition {
        self.native_taskbar_position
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

/// The only mutable access to a rendered row. Derived lines are rebuilt by the
/// owner after each edit, so labels, numeric values and measured widths stay aligned.
struct RowMut<'a> {
    value: &'a mut DisplayValue,
    width_hint: &'a mut String,
    process_parts: &'a mut Option<(String, String)>,
}

impl DisplayContent {
    /// Renderer fixtures choose an exact string independently of rate rounding.
    #[cfg(test)]
    pub(crate) fn for_render_test(item: MonitorItem, value: &str) -> Self {
        Self::from_values(
            NetworkUnit::Kibibytes,
            [(
                DisplayValue {
                    item,
                    label: format!("{} ", item.label()),
                    value: value.into(),
                },
                format!("{} 9999.9 KiB/s", item.label()),
            )],
        )
    }

    fn from_values(
        network_unit: NetworkUnit,
        values: impl IntoIterator<Item = (DisplayValue, String)>,
    ) -> Self {
        let (items, width_hints): (Vec<_>, Vec<_>) = values.into_iter().unzip();
        Self {
            lines: items
                .iter()
                .map(|item| format!("{}{}", item.label, item.value))
                .collect(),
            process_parts: vec![None; items.len()],
            items,
            width_hints,
            taskbar_frame: None,
            network_unit,
            ranking_area_width: 0,
            native_taskbar_position: crate::display_settings::NativeTaskbarPosition::default(),
        }
    }

    fn edit_rows(&mut self, mut edit: impl FnMut(RowMut<'_>)) {
        for (((line, value), width_hint), process_parts) in self
            .lines
            .iter_mut()
            .zip(&mut self.items)
            .zip(&mut self.width_hints)
            .zip(&mut self.process_parts)
        {
            edit(RowMut {
                value,
                width_hint,
                process_parts,
            });
            line.clear();
            line.reserve(value.label.len() + value.value.len());
            line.push_str(&value.label);
            line.push_str(&value.value);
        }
    }
}
