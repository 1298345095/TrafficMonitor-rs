//! Concrete metric and process-ranking projection without I/O or native handles.
use super::{DisplayContent, DisplayValue};
use crate::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    localization::text,
    monitor::{BaseSnapshot, MemoryReading, Reading},
    process_monitor::{CaptureState, Direction},
    process_ranking::ProcessRanking,
};

impl DisplaySettings {
    #[must_use]
    pub fn content(&self, snapshot: Option<&BaseSnapshot>) -> DisplayContent {
        self.content_for_items(snapshot, self.items())
    }

    /// Formats a view's concrete metrics from one shared snapshot and unit preferences.
    #[must_use]
    pub fn content_for_items(
        &self,
        snapshot: Option<&BaseSnapshot>,
        items: &[MonitorItem],
    ) -> DisplayContent {
        DisplayContent::from_values(
            self.network_unit(),
            items.iter().map(|item| {
                (
                    DisplayValue {
                        item: *item,
                        label: format!("{} ", item.label()),
                        value: self.item_value(*item, snapshot),
                    },
                    width_hint(self, *item),
                )
            }),
        )
        .with_native_taskbar_position(self.native_taskbar_position())
    }

    #[must_use]
    pub fn item_value(&self, item: MonitorItem, snapshot: Option<&BaseSnapshot>) -> String {
        match item {
            MonitorItem::TotalSpeed => match snapshot.map(|s| &s.network) {
                Some(Reading::Available(rate)) => rate.total_bytes_per_second().map_or_else(
                    || text("ui.unavailable").into(),
                    |bytes| self.network_unit().format(bytes),
                ),
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::TodayTraffic
            | MonitorItem::ProcessUpload
            | MonitorItem::ProcessDownload => text("ui.unavailable").into(),
            MonitorItem::Upload | MonitorItem::Download => match snapshot.map(|s| &s.network) {
                Some(Reading::Available(rate)) => {
                    self.network_unit().format(if item == MonitorItem::Upload {
                        rate.upload_bytes_per_second
                    } else {
                        rate.download_bytes_per_second
                    })
                }
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::Cpu => match snapshot.map(|s| &s.cpu_percent) {
                Some(Reading::Available(value)) => format!("{value:.1}%"),
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::Gpu => match snapshot.map(|s| &s.gpu.percent) {
                Some(Reading::Available(value)) => format!("{value:.1}%"),
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::Disk => match snapshot.map(|s| &s.disk.percent) {
                Some(Reading::Available(value)) => format!("{value:.0}%"),
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::CpuFrequency => match snapshot.map(|s| &s.cpu_frequency_ghz) {
                Some(Reading::Available(value)) => format!("{value:.2} GHz"),
                Some(Reading::Unavailable(_)) => text("ui.unavailable").into(),
                _ => text("ui.sampling").into(),
            },
            MonitorItem::Memory => match snapshot.map(|s| s.memory) {
                Some(MemoryReading::Available {
                    used_bytes,
                    total_bytes,
                }) if total_bytes > 0 => self.memory_unit().format(used_bytes, total_bytes),
                _ => text("ui.unavailable").into(),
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
        self.content_for_items_with_processes(snapshot, self.items(), ranking, show_name)
    }

    /// A compact floating projection may be empty without changing the saved selection.
    pub(crate) fn content_for_items_with_processes(
        &self,
        snapshot: Option<&BaseSnapshot>,
        items: &[MonitorItem],
        ranking: &ProcessRanking,
        show_name: bool,
    ) -> DisplayContent {
        let mut content = self.content_for_items(snapshot, items);
        content.edit_rows(|row| {
            let item = row.value.item;
            let direction = match item {
                MonitorItem::ProcessUpload => Direction::Upload,
                MonitorItem::ProcessDownload => Direction::Download,
                _ => return,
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
                    .network_unit()
                    .format(top.first().map_or(0.0, |row| row.rate(direction))),
                CaptureState::Partial => top.first().map_or_else(
                    || "—".into(),
                    |row| format!("≥ {}", self.network_unit().format(row.rate(direction))),
                ),
                CaptureState::Interrupted => text("ui.interrupted").into(),
                CaptureState::Starting => text("ui.sampling").into(),
                CaptureState::Idle => text("ui.disabled").into(),
                CaptureState::Failed => text("ui.unavailable").into(),
            };
            row.value.label = format!("{label} ");
            row.value.value.clone_from(&rate);
            *row.width_hint = format!("{} {} 9999.9 Gbit/s", item.label(), text("ui.process_name"));
            *row.process_parts = Some((label, rate));
        });
        content
    }
}

fn width_hint(settings: &DisplaySettings, item: MonitorItem) -> String {
    let value = match item {
        MonitorItem::Upload
        | MonitorItem::Download
        | MonitorItem::TotalSpeed
        | MonitorItem::ProcessUpload
        | MonitorItem::ProcessDownload => match settings.network_unit() {
            NetworkUnit::AutomaticBytes => "9999.9 GiB/s",
            NetworkUnit::Kibibytes => "9999.9 KiB/s",
            NetworkUnit::Mibibytes => "9999.9 MiB/s",
            NetworkUnit::AutomaticBits => "9999.9 Gbit/s",
        },
        MonitorItem::Cpu | MonitorItem::Gpu | MonitorItem::Disk => "100.0%",
        MonitorItem::CpuFrequency => "99.99 GHz",
        MonitorItem::TodayTraffic => "999.99 TB",
        MonitorItem::Memory => match settings.memory_unit() {
            MemoryUnit::Percent => "100%",
            MemoryUnit::Mebibytes => "999999/999999 MiB",
            MemoryUnit::Gibibytes => "999.9/999.9 GiB",
        },
    };
    format!("{} {value}", item.label())
}
