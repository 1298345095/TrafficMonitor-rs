//! Maps only supported appearance values from the user's confirmed host snapshot.
use super::super::HostSettingsImport;
use crate::{
    display_settings::MonitorItem,
    taskbar_appearance::{Appearance, Colors, MemoryFormat, SpeedUnit, item_index},
};

pub(in crate::host_settings) fn import_candidate(
    import: &HostSettingsImport,
    current: &Appearance,
) -> (Appearance, Vec<(String, String)>) {
    let mut candidate = current.clone();
    let mut keys = Vec::new();
    map_font_labels(import, &mut candidate, &mut keys);
    map_current_colors(import, &mut candidate, &mut keys);
    map_format(import, &mut candidate, &mut keys);
    map_layout_graph(import, &mut candidate, &mut keys);
    map_presets(import, &mut candidate, &mut keys);
    (candidate, keys)
}
fn map_font_labels(
    import: &HostSettingsImport,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
) {
    if let Some(face) = import.get("task_bar", "font_name").filter(|face| {
        !face.is_empty() && face.encode_utf16().count() <= 31 && !face.contains('\0')
    }) {
        candidate.font.face = face.into();
        mapped(keys, "task_bar", "font_name");
    }
    if let Some(points) = import
        .get("task_bar", "font_size")
        .and_then(|value| value.parse().ok())
        .filter(|points| (5..=72).contains(points))
    {
        candidate.font.points = points;
        mapped(keys, "task_bar", "font_size");
    }
    if let Some(style) = import
        .get("task_bar", "font_style")
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|style| *style <= 15)
    {
        candidate.font.style = style;
        mapped(keys, "task_bar", "font_style");
    }
    for (item, section, key) in [
        (MonitorItem::Upload, "task_bar", "up_string"),
        (MonitorItem::Download, "task_bar", "down_string"),
        (MonitorItem::Cpu, "task_bar", "cpu_string"),
        (MonitorItem::Memory, "task_bar", "memory_string"),
        (MonitorItem::Gpu, "task_bar", "gpu_string"),
        (MonitorItem::Disk, "task_bar", "hdd_string"),
        (MonitorItem::CpuFrequency, "task_bar", "cpu_freq_string"),
        (MonitorItem::TotalSpeed, "task_bar", "total_speed_string"),
        (
            MonitorItem::TodayTraffic,
            "task_bar",
            "today_traffic_string",
        ),
        (
            MonitorItem::ProcessUpload,
            "plugin_display_str_taskbar_window",
            "SpdUp01",
        ),
        (
            MonitorItem::ProcessDownload,
            "plugin_display_str_taskbar_window",
            "SpdDn01",
        ),
    ] {
        if let Some(label) = import
            .get(section, key)
            .filter(|label| !label.contains('\0') && label.encode_utf16().count() <= 1024)
        {
            candidate.item_mut(item).label = Some(label.into());
            mapped(keys, section, key);
        }
    }
}
fn map_current_colors(
    import: &HostSettingsImport,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
) {
    if let Some(each) = import
        .get("task_bar", "specify_each_item_color")
        .and_then(boolean)
    {
        candidate.colors.per_item = each;
        mapped(keys, "task_bar", "specify_each_item_color");
    }
    if let Some(raw) = import.get("task_bar", "task_bar_text_color") {
        if apply_colors(raw, &mut candidate.colors, 0xff_ff_ff) {
            mapped(keys, "task_bar", "task_bar_text_color");
        }
    }
    for (key, target) in [
        ("task_bar_back_color", &mut candidate.colors.background),
        ("transparent_color", &mut candidate.colors.transparent),
        ("status_bar_color", &mut candidate.colors.graph),
    ] {
        if let Some(value) = import.get("task_bar", key).and_then(color) {
            *target = value;
            mapped(keys, "task_bar", key);
        }
    }
}
fn map_layout_graph(
    import: &HostSettingsImport,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
) {
    for (key, target) in [
        ("value_right_align", &mut candidate.layout.right_align),
        ("horizontal_arrange", &mut candidate.layout.horizontal),
        ("show_status_bar", &mut candidate.graph.utilization),
        ("show_netspeed_figure", &mut candidate.graph.network),
        ("cm_graph_type", &mut candidate.graph.scrolling),
        ("show_graph_dashed_box", &mut candidate.graph.dashed_box),
        ("auto_adapt_light_theme", &mut candidate.follow_system),
        (
            "auto_save_taskbar_color_settings_to_preset",
            &mut candidate.auto_save_preset,
        ),
        (
            "graph_color_following_system",
            &mut candidate.graph_follow_system,
        ),
    ] {
        if let Some(value) = import.get("task_bar", key).and_then(boolean) {
            *target = value;
            mapped(keys, "task_bar", key);
        }
    }
    macro_rules! number {
        ($key:literal, $target:expr, $minimum:literal, $maximum:literal) => {
            if let Some(value) = import
                .get("task_bar", $key)
                .and_then(|value| value.parse().ok())
                .filter(|value| ($minimum..=$maximum).contains(value))
            {
                $target = value;
                mapped(keys, "task_bar", $key);
            }
        };
    }
    number!("digits_number", candidate.layout.digits, 3, 7);
    number!("item_space", candidate.layout.item_space, 0, 32);
    number!("vertical_margin", candidate.layout.vertical_margin, -10, 10);
    number!("window_offset_left", candidate.layout.offset_left, -32, 32);
    number!("window_offset_top", candidate.layout.offset_top, -32, 32);
    number!(
        "netspeed_figure_max_value",
        candidate.graph.network_max,
        1,
        1024
    );
    number!("dark_default_style", candidate.dark_preset, 0, 3);
    number!("light_default_style", candidate.light_preset, 0, 3);
    if let Some(value) = import
        .get("task_bar", "netspeed_figure_max_value_unit")
        .and_then(|value| match value {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        })
    {
        candidate.graph.network_mib = value;
        mapped(keys, "task_bar", "netspeed_figure_max_value_unit");
    }
}
fn map_presets(
    import: &HostSettingsImport,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
) {
    for (index, preset) in candidate.presets.iter_mut().enumerate() {
        let prefix = format!("default{}_", index + 1);
        let text_key = format!("{prefix}text_color");
        if let Some(raw) = import.get("taskbar_default_style", &text_key) {
            let fallback = [0xff_ff_ff, 4_574_711, 31_957, 0][index];
            if apply_colors(raw, preset, fallback) {
                mapped(keys, "taskbar_default_style", &text_key);
            }
        }
        for (suffix, target) in [
            ("back_color", &mut preset.background),
            ("transparent_color", &mut preset.transparent),
            ("status_bar_color", &mut preset.graph),
        ] {
            let key = format!("{prefix}{suffix}");
            if let Some(value) = import.get("taskbar_default_style", &key).and_then(color) {
                *target = value;
                mapped(keys, "taskbar_default_style", &key);
            }
        }
        let key = format!("{prefix}specify_each_item_color");
        if let Some(value) = import.get("taskbar_default_style", &key).and_then(boolean) {
            preset.per_item = value;
            mapped(keys, "taskbar_default_style", &key);
        }
    }
}
fn map_format(
    import: &HostSettingsImport,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
) {
    let byte = import.get("task_bar", "unit_byte");
    let speed = import.get("task_bar", "task_bar_speed_unit");
    if byte.is_some() || speed.is_some() {
        let unit = match (byte.map_or(Some(true), boolean), speed.unwrap_or("0")) {
            (Some(true), "0") => Some(SpeedUnit::AutoBytes),
            (Some(true), "1") => Some(SpeedUnit::KiBBytes),
            (Some(true), "2") => Some(SpeedUnit::MiBBytes),
            (Some(false), "0") => Some(SpeedUnit::AutoBits1024),
            (Some(false), "1") => Some(SpeedUnit::KiBBits),
            (Some(false), "2") => Some(SpeedUnit::MiBBits),
            _ => None,
        };
        if let Some(unit) = unit {
            candidate.format.speed = Some(unit);
            if byte.is_some() {
                mapped(keys, "task_bar", "unit_byte");
            }
            if speed.is_some() {
                mapped(keys, "task_bar", "task_bar_speed_unit");
            }
        }
    }
    for (key, target) in [
        ("task_bar_speed_short_mode", &mut candidate.format.short),
        ("task_bar_hide_unit", &mut candidate.format.hide_unit),
        ("task_bar_hide_percent", &mut candidate.format.hide_percent),
        (
            "separate_value_unit_with_space",
            &mut candidate.format.space,
        ),
    ] {
        if let Some(value) = import.get("task_bar", key).and_then(boolean) {
            *target = value;
            mapped(keys, "task_bar", key);
        }
    }
    if let Some(value) = import
        .get("task_bar", "memory_display")
        .and_then(|value| match value {
            "0" => Some(MemoryFormat::Percent),
            "1" => Some(MemoryFormat::Used),
            "2" => Some(MemoryFormat::Available),
            _ => None,
        })
    {
        candidate.format.memory = value;
        mapped(keys, "task_bar", "memory_display");
    }
}
fn mapped(keys: &mut Vec<(String, String)>, section: &str, key: &str) {
    keys.push((section.into(), key.into()));
}
fn boolean(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}
fn color(value: &str) -> Option<u32> {
    value.parse().ok().filter(|value| *value <= 0xff_ff_ff)
}
fn apply_colors(raw: &str, target: &mut Colors, fallback: u32) -> bool {
    let Some(values) = raw
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(color)
        .collect::<Option<Vec<_>>>()
        .filter(|values| !values.is_empty())
    else {
        return false;
    };
    // Lite's std::set follows DisplayItem ordinals: total speed (slot 6) precedes CPU frequency.
    // Plugin runtime ordinals cannot be assigned to Rust items.
    for (index, item) in [
        (0, MonitorItem::Upload),
        (1, MonitorItem::Download),
        (2, MonitorItem::Cpu),
        (3, MonitorItem::Memory),
        (4, MonitorItem::Gpu),
        (5, MonitorItem::Disk),
        (6, MonitorItem::TotalSpeed),
        (7, MonitorItem::CpuFrequency),
        (8, MonitorItem::TodayTraffic),
    ] {
        // Lite fills each missing slot from the first integer in this setting's
        // default string, including when the imported list ends between a pair.
        target.items[item_index(item)] = [
            values.get(index * 2).copied().unwrap_or(fallback),
            values.get(index * 2 + 1).copied().unwrap_or(fallback),
        ];
    }
    true
}
