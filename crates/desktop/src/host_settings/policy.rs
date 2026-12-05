//! Preserve-versus-replace rules and source-entry outcome rules, without filesystem access.
use super::{
    ImportedPreference, ReimportPolicy,
    candidates::{legacy_item, supported_mask},
    receipt::display_value,
};
use crate::{
    display_settings::{DisplaySettings, MonitorItem},
    taskbar_appearance::Appearance,
};
use serde_json::Value;

pub(super) fn protect_inherited_appearance_units(
    prior: Option<&Value>,
    policy: ReimportPolicy,
    display: &DisplaySettings,
    current: &Appearance,
    candidate: &mut Appearance,
    keys: &mut Vec<(String, String)>,
    has_native_display: bool,
) -> Vec<(String, String)> {
    if prior.is_none() || policy == ReimportPolicy::ReplaceChanges {
        return Vec::new();
    }
    let native = display_value(display);
    let baseline = prior.and_then(|value| value.get("display_baseline"));
    let changed = |field: &str| {
        baseline
            .and_then(|value| value.get(field))
            .map_or(has_native_display, |before| before != &native[field])
    };
    let network = current.format.speed.is_none() && changed("network");
    let memory = current.format.memory == crate::taskbar_appearance::MemoryFormat::Inherit
        && changed("memory");
    if network {
        candidate.format.speed = current.format.speed;
    }
    if memory {
        candidate.format.memory = current.format.memory;
    }
    let mut protected = Vec::new();
    keys.retain(|(section, key)| {
        let shared = section == "task_bar"
            && ((network && matches!(key.as_str(), "unit_byte" | "task_bar_speed_unit"))
                || (memory && key == "memory_display"));
        if shared {
            protected.push((section.clone(), key.clone()));
        }
        !shared
    });
    protected
}

pub(super) fn mark_protected_appearance_units(
    entries: &mut [ImportedPreference],
    keys: &[(String, String)],
) {
    for entry in entries {
        if entry.effective()
            && keys
                .iter()
                .any(|(section, key)| section == &entry.section && key == &entry.key)
        {
            entry.status = "未生效：保留新版共享单位选择".into();
        }
    }
}

pub(super) fn mark_partial_appearance_colors(
    entries: &mut [ImportedPreference],
    keys: &[(&str, &str)],
) {
    for entry in entries {
        if entry.effective()
            && keys.contains(&(entry.section.as_str(), entry.key.as_str()))
            && entry.key.ends_with("text_color")
            && entry
                .value
                .split(',')
                .filter(|value| !value.trim().is_empty())
                .count()
                > 18
        {
            entry.status = "部分应用：任务栏内建颜色已保存；其余颜色原值保留".into();
        }
    }
}

pub(super) fn partial_display_entry(entry: &ImportedPreference) -> bool {
    match entry.key.as_str() {
        "tbar_display_item" => entry
            .value
            .parse::<u32>()
            .is_ok_and(|mask| mask & !supported_mask() != 0),
        "item_order" => entry
            .value
            .split(',')
            .filter_map(|value| value.trim().parse::<usize>().ok())
            .any(|ordinal| {
                !MonitorItem::ALL
                    .into_iter()
                    .any(|item| legacy_item(item).is_some_and(|(_, known)| known == ordinal))
            }),
        _ => false,
    }
}

impl ReimportPolicy {
    pub(super) fn preserves(self, key: &str, baseline: &Value, current: &Value) -> bool {
        self == Self::PreserveChanges && !baseline_matches(key, Some(baseline), current)
    }
}

pub(super) fn baseline_matches(key: &str, baseline: Option<&Value>, current: &Value) -> bool {
    let Some(baseline) = baseline.filter(|value| !value.is_null()) else {
        return false;
    };
    if key == "appearance_baseline" {
        return Appearance::from_json(baseline.clone())
            .ok()
            .zip(Appearance::from_json(current.clone()).ok())
            .is_some_and(|(before, now)| before == now);
    }
    baseline == current
}
