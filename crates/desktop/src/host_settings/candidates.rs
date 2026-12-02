//! Pure mappings from a frozen host snapshot into feature-owned settings.
//! No feature module needs to know about import receipts or commit orchestration.
use super::{HostSettingsImport, ImportedPreference};
use crate::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    floating::FloatingSettings,
    host_shortcuts::{Host, ShortcutChoice},
    notifications::{NotificationSettings, TrafficUnit},
    process_ranking::ProcessRankingSettings,
};
use std::path::PathBuf;

mod appearance;
mod skins;
pub(super) use appearance::import_candidate as appearance_candidate;
pub(super) use skins::import_candidate as skin_candidate;

impl HostSettingsImport {
    #[allow(
        clippy::too_many_lines,
        reason = "keep one display import candidate and its applied source keys together"
    )]
    pub(super) fn display_candidate(
        &self,
        current: &DisplaySettings,
    ) -> (DisplaySettings, Vec<(&'static str, &'static str)>) {
        let mut mapped = Vec::new();
        let mut items = current.items().to_vec();
        if let Some(mask) = self
            .get("task_bar", "tbar_display_item")
            .and_then(|v| v.parse::<u32>().ok())
        {
            let selected: Vec<_> = MonitorItem::ALL
                .into_iter()
                .filter(|item| legacy_item(*item).is_some_and(|(bit, _)| mask & (1 << bit) != 0))
                .collect();
            if !selected.is_empty() {
                let native = items
                    .into_iter()
                    .filter(|item| legacy_item(*item).is_none());
                items = selected.into_iter().chain(native).collect();
                mapped.push(("task_bar", "tbar_display_item"));
            }
        }
        if let Some(order) = self.get("task_bar", "item_order") {
            if let Ok(mut order) = order
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().parse::<usize>())
                .collect::<Result<Vec<_>, _>>()
            {
                // Source bit IDs and Lite ordering ordinals differ after GPU. Map only
                // built-in items actually implemented by this application version.
                order.extend(
                    MonitorItem::ALL
                        .into_iter()
                        .filter_map(|item| legacy_item(item).map(|(_, ordinal)| ordinal)),
                );
                let mut ordered = Vec::new();
                for ordinal in order {
                    if let Some(item) = MonitorItem::ALL.into_iter().find(|item| {
                        legacy_item(*item)
                            .is_some_and(|(_, source_ordinal)| source_ordinal == ordinal)
                    }) {
                        if items.contains(&item) && !ordered.contains(&item) {
                            ordered.push(item);
                        }
                    }
                }
                ordered.extend(
                    items
                        .into_iter()
                        .filter(|item| legacy_item(*item).is_none()),
                );
                items = ordered;
                mapped.push(("task_bar", "item_order"));
            }
        }
        if let Some(selected) = self.process_items(&items) {
            items = selected;
            mapped.push(("task_bar", "plugin_display_item"));
            if self.get("task_bar", "tbar_display_item") == Some("0") {
                mapped.push(("task_bar", "tbar_display_item"));
            }
        }
        let mut network = current.network_unit();
        let bytes = self
            .get("task_bar", "unit_byte")
            .map_or(Some(true), parse_bool);
        let speed = self.get("task_bar", "task_bar_speed_unit").unwrap_or("0");
        if self.get("task_bar", "unit_byte").is_some()
            || self.get("task_bar", "task_bar_speed_unit").is_some()
        {
            if let Some(value) = match (bytes, speed) {
                (Some(true), "0") => Some(NetworkUnit::AutomaticBytes),
                (Some(true), "1") => Some(NetworkUnit::Kibibytes),
                (Some(true), "2") => Some(NetworkUnit::Mibibytes),
                (Some(false), "0") => Some(NetworkUnit::AutomaticBits),
                _ => None,
            } {
                network = value;
                mapped.extend([
                    ("task_bar", "unit_byte"),
                    ("task_bar", "task_bar_speed_unit"),
                ]);
            }
        }
        let mut memory = current.memory_unit();
        if self.get("task_bar", "memory_display") == Some("0") {
            memory = MemoryUnit::Percent;
            mapped.push(("task_bar", "memory_display"));
        }
        let mut refresh = current.refresh_ms();
        if let Some(ms) = self
            .get("general", "monitor_time_span")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|ms| (250..=3000).contains(ms))
        {
            refresh = ms;
            mapped.push(("general", "monitor_time_span"));
        }
        let disk = if self.get("general", "hard_disk_name") == Some("_Total") {
            mapped.push(("general", "hard_disk_name"));
            None
        } else {
            current.disk_device().map(str::to_owned)
        };
        let (target, target_keys) = self.taskbar_target_candidate(current.taskbar_target());
        mapped.extend(target_keys);
        (
            DisplaySettings::new(items, network, memory, refresh)
                .expect("validated candidate")
                .with_cpu_usage_method(current.cpu_usage_method())
                .with_gpu_device(current.gpu_device().map(str::to_owned))
                .with_disk_device(disk)
                .with_taskbar_target(target),
            mapped,
        )
    }

    pub(super) fn process_items(&self, current: &[MonitorItem]) -> Option<Vec<MonitorItem>> {
        // Pinned GetItemId(): SpdUp01 / SpdDn01; host StringSet uses commas.
        // Runtime-dependent plugin ordering ordinals remain retained only.
        let selection = self.get("task_bar", "plugin_display_item")?;
        let ids: Vec<_> = selection.split(',').map(str::trim).collect();
        let mut items: Vec<_> = current
            .iter()
            .copied()
            .filter(|item| {
                !matches!(
                    item,
                    MonitorItem::ProcessUpload | MonitorItem::ProcessDownload
                )
            })
            .collect();
        if self
            .get("task_bar", "tbar_display_item")
            .and_then(|value| value.parse::<u32>().ok())
            == Some(0)
        {
            items.retain(|item| legacy_item(*item).is_none());
        }
        for (id, item) in [
            ("SpdUp01", MonitorItem::ProcessUpload),
            ("SpdDn01", MonitorItem::ProcessDownload),
        ] {
            if ids.contains(&id) {
                items.push(item);
            }
        }
        (!items.is_empty()).then_some(items)
    }

    pub(super) fn ranking_area(&self) -> Option<bool> {
        self.get("task_bar", "plugin_display_item")
            .map(|selection| {
                selection
                    .split(',')
                    .map(str::trim)
                    .any(|id| id == "TransparentArea")
            })
    }

    pub(super) fn ranking_candidate(
        &self,
        current: &ProcessRankingSettings,
    ) -> (ProcessRankingSettings, Vec<(&'static str, &'static str)>) {
        let mut value = current.clone();
        let mut keys = Vec::new();
        if let Some(enabled) = self.ranking_area() {
            value.transparent_area = enabled;
            keys.push(("task_bar", "plugin_display_item"));
        }
        for (section, target) in [
            ("task_bar", &mut value.taskbar_tooltip_enabled),
            ("config", &mut value.floating_tooltip_enabled),
        ] {
            if let Some(enabled) = self.get(section, "show_tool_tip").and_then(parse_bool) {
                *target = enabled;
                keys.push((section, "show_tool_tip"));
            }
        }
        (value, keys)
    }

    pub(super) fn floating_candidate(
        &self,
        current: &FloatingSettings,
    ) -> (FloatingSettings, Vec<(&'static str, &'static str)>) {
        let mut value = current.clone();
        let mut keys = Vec::new();
        for (key, target) in [
            ("always_on_top", &mut value.always_on_top),
            ("lock_window_pos", &mut value.locked),
            ("mouse_penetrate", &mut value.click_through),
            ("show_task_bar_wnd", &mut value.taskbar_visible),
            ("hide_main_wnd_when_fullscreen", &mut value.hide_fullscreen),
        ] {
            if let Some(v) = self.get("config", key).and_then(parse_bool) {
                *target = v;
                keys.push(("config", key));
            }
        }
        if let Some(hidden) = self.get("config", "hide_main_window").and_then(parse_bool) {
            value.visible = !hidden;
            keys.push(("config", "hide_main_window"));
        }
        if let Some((x, y)) = self
            .get("config", "position_x")
            .and_then(|v| v.parse::<i32>().ok())
            .zip(
                self.get("config", "position_y")
                    .and_then(|v| v.parse::<i32>().ok()),
            )
        {
            value.position = Some((x, y));
            keys.extend([("config", "position_x"), ("config", "position_y")]);
        }
        (value, keys)
    }

    pub(super) fn notification_candidate(
        &self,
        current: &NotificationSettings,
    ) -> (NotificationSettings, Vec<(&'static str, &'static str)>) {
        let mut value = current.clone();
        let mut mapped = Vec::new();
        for (key, target) in [
            ("traffic_tip_enable", &mut value.traffic_tip_enable),
            (
                "memory_usage_tip_enable",
                &mut value.memory_usage_tip_enable,
            ),
        ] {
            if let Some(v) = self.get("notify_tip", key).and_then(parse_bool) {
                *target = v;
                mapped.push(("notify_tip", key));
            }
        }
        if let Some(v) = self
            .get("notify_tip", "traffic_tip_value")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|v| (1..=32767).contains(v))
        {
            value.traffic_tip_value = v;
            mapped.push(("notify_tip", "traffic_tip_value"));
        }
        if let Some(v) = self
            .get("notify_tip", "memory_tip_value")
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|v| (1..=100).contains(v))
        {
            value.memory_tip_value = v;
            mapped.push(("notify_tip", "memory_tip_value"));
        }
        if let Some(v) = match self.get("notify_tip", "traffic_tip_unit") {
            Some("0") => Some(TrafficUnit::Mb),
            Some("1") => Some(TrafficUnit::Gb),
            _ => None,
        } {
            value.traffic_tip_unit = v;
            mapped.push(("notify_tip", "traffic_tip_unit"));
        }
        (value, mapped)
    }
}

pub(super) fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        value => value.parse::<i64>().ok().map(|n| n != 0),
    }
}

pub(super) fn shortcut_candidate<'a>(
    import: &HostSettingsImport,
    host: Host,
    current: &ShortcutChoice,
    entries: &mut [ImportedPreference],
) -> (ShortcutChoice, Vec<(&'a str, &'a str)>) {
    let mut choice = current.clone();
    let mut keys = Vec::new();
    let section = host.section();
    let mut invalid = None;
    if let Some(raw) = import.get(section, "double_click_action") {
        if let Some(action) = host.from_legacy(raw) {
            choice.action = action;
            keys.push((section, "double_click_action"));
        } else {
            invalid = Some("未生效：未知双击动作序号；原值保留，不执行其他目标");
        }
    }
    if let Some(raw) = import.get(section, "double_click_exe") {
        choice.program = PathBuf::from(raw);
        keys.push((section, "double_click_exe"));
    }
    if crate::host_shortcuts::validate(host, &choice).is_err() {
        invalid = Some("未生效：指定程序须为完整 .exe 路径；原值保留，请重新选择");
    }
    if let Some(reason) = invalid {
        for entry in entries {
            if entry.effective()
                && entry.section == section
                && matches!(
                    entry.key.as_str(),
                    "double_click_action" | "double_click_exe"
                )
            {
                entry.status = reason.into();
            }
        }
        return (current.clone(), Vec::new());
    }
    (choice, keys)
}

pub(super) fn legacy_item(item: MonitorItem) -> Option<(u32, usize)> {
    match item.key() {
        "upload" => Some((0, 0)),
        "download" => Some((1, 1)),
        "cpu" => Some((2, 2)),
        "memory" => Some((3, 3)),
        "gpu" => Some((4, 4)),
        "disk" => Some((9, 5)),
        "total-speed" => Some((10, 6)),
        "cpu-frequency" => Some((11, 7)),
        "today-traffic" => Some((12, 8)),
        _ => None,
    }
}

pub(super) fn supported_mask() -> u32 {
    MonitorItem::ALL
        .into_iter()
        .filter_map(legacy_item)
        .fold(0, |mask, (bit, _)| mask | (1 << bit))
}
