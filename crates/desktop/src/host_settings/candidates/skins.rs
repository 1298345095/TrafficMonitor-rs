//! Host-specific skin selection and overrides; skin loading never imports host settings.
use super::super::HostSettingsImport;
use crate::skins::{SkinSettings, colors_from, default_label, font_from, parse_bool};
use std::path::Path;

pub(in crate::host_settings) fn import_candidate(
    ini: &HostSettingsImport,
    current: &SkinSettings,
) -> (SkinSettings, Vec<(String, String)>) {
    let mut settings = current.clone();
    let mut keys = Vec::new();
    if let Some(v) = ini.get("config", "show_cpu_memory")
        && let Some(v) = parse_bool(v)
    {
        settings.large = v;
        keys.push(("config".into(), "show_cpu_memory".into()));
    }
    let selected = ini.get("config", "skin_selected");
    if let Some(name) = selected {
        let name = name.replace('\\', "/");
        let name = name
            .strip_prefix("./skins/")
            .unwrap_or(&name)
            .trim_matches('/');
        let directory = if name.is_empty() {
            None
        } else {
            Some(
                ini.source
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join("skins")
                    .join(name),
            )
        };
        if settings.select_directory(directory).is_err() {
            return (current.clone(), keys);
        }
        settings.font = None;
        settings.colors = None;
        settings.labels = None;
        settings.item_overrides.clear();
        keys.push(("config".into(), "skin_selected".into()));
        let section = format!("skin_{name}");
        let font = font_from(|key| ini.get(&section, key));
        let font_valid = font.is_ok();
        settings.font = font.ok().flatten();
        let colors = colors_from(|key| ini.get(&section, key), 16384);
        let colors_valid = colors.is_ok();
        settings.colors = colors.ok().flatten();
        let names = ["up", "down", "cpu", "memory"];
        if names
            .iter()
            .any(|key| ini.get(&section, &format!("{key}_string")).is_some())
        {
            settings.labels = Some(names.map(|key| {
                ini.get(&section, &format!("{key}_string"))
                    .map_or_else(|| default_label(key), str::to_owned)
            }));
        }
        for entry in &ini.entries {
            if entry.effective()
                && entry.section == section
                && [
                    "font_name",
                    "font_size",
                    "font_style",
                    "text_color",
                    "specify_each_item_color",
                    "up_string",
                    "down_string",
                    "cpu_string",
                    "memory_string",
                ]
                .contains(&entry.key.as_str())
                && (!entry.key.starts_with("font_") || font_valid)
                && (!matches!(entry.key.as_str(), "text_color" | "specify_each_item_color")
                    || colors_valid)
            {
                keys.push((section.clone(), entry.key.clone()));
            }
        }
    }
    (settings, keys)
}
