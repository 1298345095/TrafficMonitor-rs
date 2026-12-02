//! Apply taskbar-specific presentation without changing shared display preferences.
use super::{DisplayContent, TaskbarFrame};
use crate::{
    display_settings::MonitorItem,
    localization as l10n,
    monitor::{BaseSnapshot, MemoryReading, Reading},
    taskbar_appearance::{Appearance, MemoryFormat, ThemeState, item_index, size_value},
};

// One representative per binary scale also reaches every decimal bit-rate prefix.
const UNIT_SAMPLES_BYTES_PER_SECOND: [f64; 5] = [
    0.0,
    1024.0,
    1_048_576.0,
    1_073_741_824.0,
    1_099_511_627_776.0,
];

impl DisplayContent {
    /// Reserve the selected digit budget for every unit the active formatter can produce.
    /// The renderer measures each candidate with the actual font; suffix character counts are
    /// insufficient for proportional fonts (for example, KiB/s and MiB/s have different widths).
    pub(crate) fn taskbar_width_hints_for_row(&self, index: usize) -> Vec<String> {
        let fallback = || vec![self.width_hints[index].clone()];
        let Some(frame) = self.taskbar_frame() else {
            return fallback();
        };
        let value = &self.items[index];
        if !matches!(
            value.item,
            MonitorItem::Upload | MonitorItem::Download | MonitorItem::TotalSpeed
        ) {
            return fallback();
        }
        let appearance = &frame.appearance;
        // Digits occupy their configured cells; the decimal point needs its own space too.
        let digits = format!(
            "{}.8",
            "8".repeat(usize::from(appearance.layout.digits.saturating_sub(1)))
        );
        let mut hints = UNIT_SAMPLES_BYTES_PER_SECOND
            .map(|bytes| {
                let formatted = appearance.format.speed.map_or_else(
                    || {
                        appearance
                            .format
                            .native_network_value(self.network_unit, bytes)
                    },
                    |unit| appearance.format.network_value(unit, bytes),
                );
                let suffix = formatted.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
                format!("{}{digits}{suffix}", value.label)
            })
            .to_vec();
        // Collection state changes must not resize the numeric column either.
        hints.extend(
            ["ui.sampling", "ui.unavailable"]
                .map(|key| format!("{}{}", value.label, l10n::text(key))),
        );
        hints
    }
}

impl Appearance {
    /// Derives text and graph values from the same concrete snapshot.
    #[must_use]
    pub fn content(
        &self,
        mut content: DisplayContent,
        snapshot: Option<&BaseSnapshot>,
        observation: u64,
        theme: ThemeState,
    ) -> DisplayContent {
        let network_unit = content.network_unit;
        content.edit_rows(|row| {
            let value = row.value;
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
                            || self.format.native_network_value(network_unit, bytes),
                            |unit| self.format.network_value(unit, bytes),
                        );
                    }
                }
            }
            if value.item == MonitorItem::Memory
                && self.format.memory != MemoryFormat::Inherit
                && let Some(MemoryReading::Available {
                    used_bytes,
                    total_bytes,
                }) = snapshot.map(|snapshot| snapshot.memory)
                && total_bytes > 0
            {
                value.value = match self.format.memory {
                    MemoryFormat::Percent => {
                        format!("{}%", used_bytes.saturating_mul(100) / total_bytes)
                    }
                    MemoryFormat::Used => size_value(used_bytes, self.format.space),
                    MemoryFormat::Available => {
                        size_value(total_bytes.saturating_sub(used_bytes), self.format.space)
                    }
                    MemoryFormat::Inherit => value.value.clone(),
                };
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
            *row.width_hint = if row.process_parts.is_some() {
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
            if let Some(parts) = row.process_parts.as_mut() {
                *parts = (value.label.clone(), value.value.clone());
            }
        });
        content.taskbar_frame = Some(Box::new(TaskbarFrame::from_snapshot(
            self,
            snapshot,
            observation,
            theme,
        )));
        content
    }
}
