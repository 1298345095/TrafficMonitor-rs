//! Explicit, read-only snapshots of the original host's config.ini.
use crate::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    floating::{FloatingSettings, FloatingSettingsStore},
    host_shortcuts::{Host, ShortcutChoice, ShortcutStore},
    localization::{self as l10n, LanguageSettings, LanguageStore},
    login::{LoginSettings, LoginStartup},
    notifications::{NotificationSettings, TrafficUnit},
    process_ranking::ProcessRankingSettings,
    skins::{SkinSettings, SkinSettingsStore, import_candidate as skin_candidate},
    taskbar_appearance::{Appearance, AppearanceStore, import_candidate as appearance_candidate},
    tray::{TraySettings, TrayStore},
    updates::UpdateSettings,
    user_data::UserData,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn ranking_options_value(settings: &ProcessRankingSettings) -> Value {
    json!({"transparent_area":settings.transparent_area,"taskbar_tooltip_enabled":settings.taskbar_tooltip_enabled,"floating_tooltip_enabled":settings.floating_tooltip_enabled})
}
fn ranking_options_description(settings: &ProcessRankingSettings) -> String {
    let choice = |enabled| l10n::text(if enabled { "ui.on" } else { "ui.off" });
    l10n::format(
        "ui.transparent_area_native_taskbar_tooltip_native_floating_tooltip",
        &[
            choice(settings.transparent_area),
            choice(settings.taskbar_tooltip_enabled),
            choice(settings.floating_tooltip_enabled),
        ],
    )
}
fn appearance_description(value: &Appearance) -> String {
    l10n::format(
        "ui.font_pt_custom_labels",
        &[
            &value.font.face,
            &value.font.points.to_string(),
            l10n::text(if value.layout.horizontal {
                "ui.single_row"
            } else {
                "ui.two_rows"
            }),
            &value
                .items
                .iter()
                .filter(|item| item.label.is_some())
                .count()
                .to_string(),
        ],
    )
}

// Persist canonical import state unchanged. Only this presentation boundary resolves builtin text;
// source section/key/value and arbitrary provider error payloads remain verbatim.
fn status_text(status: &str) -> String {
    let resolved = l10n::legacy_status(status);
    if l10n::is_chinese() || resolved.fallback.is_none() {
        return resolved.text.into_owned();
    }
    if let Some(error) = status
        .strip_prefix("失败：悬浮窗偏好未能保存：")
        .and_then(|s| s.strip_suffix("；原值已保留"))
    {
        return l10n::format(
            "ui.failed_to_save_floating_window_preferences_legacy_value_retained",
            &[error],
        );
    }
    for (prefix, english) in [
        ("失败：", "Failed: "),
        ("未生效：", "Not applied: "),
        ("已应用并保存：", "Applied and saved: "),
        ("已应用：", "Applied: "),
        ("已保存选择：", "Choice saved: "),
        ("部分应用：", "Partly applied: "),
    ] {
        if let Some(detail) = status.strip_prefix(prefix) {
            return format!("{english}{}", l10n::legacy_status(detail).text);
        }
    }
    resolved.text.into_owned()
}

#[derive(Clone, Debug)]
pub struct ImportedPreference {
    pub section: String,
    pub key: String,
    pub value: String,
    pub status: String,
}
impl ImportedPreference {
    fn effective(&self) -> bool {
        !self.status.starts_with("未生效：重复")
    }
}

pub struct HostSettingsImport {
    pub source: PathBuf,
    pub source_bytes: Vec<u8>,
    pub encoding: String,
    pub entries: Vec<ImportedPreference>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReimportPolicy {
    PreserveChanges,
    ReplaceChanges,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "independent feature groups report their application outcomes"
)]
pub struct SettingsImportResult {
    pub appearance_applied: bool,
    pub ranking_options_applied: bool,
    pub skins_applied: bool,
    pub floating_applied: bool,
    /// Preference file saved; the desktop separately reports resource/Shell application.
    pub tray_applied: bool,
    pub summary: String,
    pub display: Option<DisplaySettings>,
    pub notifications_applied: bool,
    pub updates_applied: bool,
    pub login_applied: bool,
    pub windows_error: Option<i32>,
    /// Actual validation/save/application failures, independent of source names and values.
    pub has_failures: bool,
}

#[path = "host_settings_taskbar_target.rs"]
mod taskbar_target_import;

impl HostSettingsImport {
    /// # Errors
    /// Reports the selected source and read/parse reason; never opens it for writing.
    pub fn read(source: &Path) -> io::Result<Self> {
        let read = || -> io::Result<Self> {
            let source = fs::canonicalize(source)?;
            let bytes = fs::read(&source)?;
            let (text, encoding) = if let Some(bytes) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
                (
                    std::str::from_utf8(bytes)
                        .map_err(io::Error::other)?
                        .to_owned(),
                    "UTF-8 BOM".into(),
                )
            } else if bytes.is_ascii() {
                (
                    String::from_utf8(bytes.clone()).map_err(io::Error::other)?,
                    "ASCII (ACP compatible)".into(),
                )
            } else {
                decode_ansi(&bytes)?
            };
            let mut entries = Vec::new();
            let mut section = String::new();
            let mut offset = 0;
            for (index, raw_line) in text.split_inclusive('\n').enumerate() {
                let line_offset = offset;
                offset += raw_line.len();
                let line = raw_line.trim();
                if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                    continue;
                }
                if line.starts_with('[') && line.ends_with(']') {
                    section = line[1..line.len() - 1].trim().into();
                    continue;
                }
                let Some((key, value)) = line.split_once('=') else {
                    return Err(io::Error::other(format!(
                        "第 {} 行不是 section 或 key=value",
                        index + 1
                    )));
                };
                if section.is_empty() || key.trim().is_empty() {
                    return Err(io::Error::other(format!("第 {} 行缺少节或键名", index + 1)));
                }
                let duplicate = legacy_key_line(&text, &section, key.trim()) != Some(line_offset);
                let value = value.trim();
                let value = value.strip_prefix(['\"', '$']).unwrap_or(value);
                let value = value.strip_suffix(['\"', '$']).unwrap_or(value);
                entries.push(ImportedPreference {
                    section: section.clone(),
                    key: key.trim().into(),
                    value: value.into(),
                    status: if duplicate {
                        "未生效：重复节/键或原版键格式未匹配；遵循原版空格优先查找，原文保留"
                    } else {
                        pending_status(&section, key.trim(), value)
                    }
                    .into(),
                });
            }
            if entries.is_empty() {
                return Err(io::Error::other("配置没有可导入的设置"));
            }
            Ok(Self {
                source,
                source_bytes: bytes,
                encoding,
                entries,
            })
        };
        read().map_err(|error| at_context(source.display().to_string(), error))
    }

    #[must_use]
    pub fn summary(&self) -> String {
        l10n::format(
            "ui.source_encoding_settings_one_time_import_the_original_file_stays_unchanged_use_the_separ",
            &[
                &self.source.display().to_string(),
                &self.encoding,
                &self.entries.len().to_string(),
            ],
        )
    }
    #[must_use]
    pub fn report(&self) -> String {
        format!(
            "{}\r\n{}",
            self.summary(),
            self.entries
                .iter()
                .map(|e| format!(
                    "[{}] {} = {} — {}",
                    e.section,
                    e.key,
                    e.value,
                    status_text(&e.status)
                ))
                .collect::<Vec<_>>()
                .join("\r\n")
        )
    }

    pub(crate) fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.effective() && entry.section == section && entry.key == key)
            .map(|entry| entry.value.as_str())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep one display import candidate and its applied source keys together"
    )]
    fn display_candidate(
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

    fn process_items(&self, current: &[MonitorItem]) -> Option<Vec<MonitorItem>> {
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
    fn ranking_area(&self) -> Option<bool> {
        self.get("task_bar", "plugin_display_item")
            .map(|selection| {
                selection
                    .split(',')
                    .map(str::trim)
                    .any(|id| id == "TransparentArea")
            })
    }
    fn ranking_candidate(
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
    fn floating_candidate(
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

    fn notification_candidate(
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

#[allow(
    unsafe_code,
    reason = "bounded Windows ANSI-to-UTF16 decoding matches the original reader"
)]
fn decode_ansi(bytes: &[u8]) -> io::Result<(String, String)> {
    use windows::Win32::Globalization::{GetACP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};
    // SAFETY: the OS query has no pointer parameters; both conversion calls borrow live,
    // bounded slices. The first computes the exact destination length before allocation.
    unsafe {
        let codepage = GetACP();
        let length = MultiByteToWideChar(codepage, MB_ERR_INVALID_CHARS, bytes, None);
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut wide = vec![0; usize::try_from(length).map_err(io::Error::other)?];
        if MultiByteToWideChar(codepage, MB_ERR_INVALID_CHARS, bytes, Some(&mut wide)) != length {
            return Err(io::Error::last_os_error());
        }
        Ok((
            String::from_utf16(&wide).map_err(io::Error::other)?,
            format!("Windows ACP {codepage}（无 BOM，与原版读取规则一致）"),
        ))
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        value => value.parse::<i64>().ok().map(|n| n != 0),
    }
}

pub struct HostSettingsStore {
    root: PathBuf,
}
impl HostSettingsStore {
    /// Activates only the already confirmed retained snapshot. A native choice on either host
    /// protects that host independently; reading preferences never executes a shortcut.
    /// # Errors
    /// Reports persistence failures; the original source is never reopened.
    pub fn promote_retained_shortcuts(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        let Some(import) = self.retained()? else {
            return Ok(false);
        };
        let mut entries = import.entries.clone();
        let store = ShortcutStore::new(&self.root);
        let mut applied = false;
        for host in Host::ALL {
            if receipt.get(host.baseline()).is_some() || store.path(host).try_exists()? {
                continue;
            }
            let (candidate, keys) =
                shortcut_candidate(&import, host, &store.load(host)?, &mut entries);
            if keys.is_empty() {
                continue;
            }
            store.save_imported(host, &candidate)?;
            for entry in &mut entries {
                if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str()))
                {
                    entry.status = "已保存：双击动作（保留快照）；仅显式双击时执行".into();
                }
            }
            receipt[host.baseline()] = json!(candidate);
            receipt["entries"] = entries_value(&entries);
            if let Err(error) = self.write(&receipt) {
                if let Err(rollback) = fs::remove_file(store.path(host)) {
                    return Err(at_context(
                        format!("双击动作状态保存失败且无法恢复：{rollback}"),
                        error,
                    ));
                }
                return Err(at_context(
                    "双击动作导入状态未保存；已恢复，可重试".into(),
                    error,
                ));
            }
            applied = true;
        }
        let updated = entries_value(&entries);
        if receipt["entries"] != updated {
            receipt["entries"] = updated;
            self.write(&receipt)?;
        }
        Ok(applied)
    }
    /// Activate exact retained host `TransparentArea` and native tooltip switches. Native ticket 44
    /// choices win; no original source or future plugin-settings receipt is reopened.
    /// # Errors
    /// Reports save failures and restores the original native bytes if the receipt fails.
    pub fn promote_retained_ranking_options(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        if receipt.get("ranking_options_baseline").is_some() || self.has_ranking_area_choice()? {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let current = ProcessRankingSettings::load(&self.root)?;
        let (candidate, keys) = import.ranking_candidate(&current);
        if keys.is_empty() {
            return Ok(false);
        }
        let path = self.root.join("process-ranking-settings.json");
        let original = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        candidate.save(&self.root)?;
        for entry in &mut import.entries {
            if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = if entry.key == "plugin_display_item" {
                    // Preserve a pending display prefix so its separate save can retry.
                    format!("{}；透明排行区域已应用（保留快照）", entry.status)
                } else {
                    "已应用：原生悬停提示（保留快照）".into()
                };
            }
        }
        receipt["ranking_options_baseline"] = ranking_options_value(&candidate);
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            let restored = if let Some(bytes) = original {
                fs::write(&path, bytes)
            } else {
                fs::remove_file(&path)
            };
            if let Err(rollback) = restored {
                return Err(at_context(
                    format!("透明排行区域导入状态未保存，且原设置无法恢复：{rollback}"),
                    error,
                ));
            }
            return Err(at_context(
                "透明排行区域导入状态未保存；原设置已恢复，可重试".into(),
                error,
            ));
        }
        Ok(true)
    }
    fn has_ranking_area_choice(&self) -> io::Result<bool> {
        match fs::read(self.root.join("process-ranking-settings.json")) {
            Ok(bytes) => {
                let value: Value = serde_json::from_slice(&bytes)?;
                Ok([
                    "transparent_area",
                    "taskbar_tooltip_enabled",
                    "floating_tooltip_enabled",
                ]
                .iter()
                .any(|key| value.get(key).is_some()))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
    /// Activates theme choices from the authorized retained snapshot, protecting native choices.
    /// # Errors
    /// Reports native/receipt failures without reopening the original configuration.
    pub fn promote_retained_skin_themes(&self) -> io::Result<bool> {
        use crate::skins::{SkinThemeSettings, SkinThemeStore, imported_directory};
        let native = SkinThemeStore::new(&self.root);
        if native.path().try_exists()? {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let mut candidate = SkinThemeSettings::default();
        let mut found = false;
        let mut results = Vec::new();
        for key in [
            "skin_auto_adapt",
            "skin_name_dark_mode",
            "skin_name_light_mode",
        ] {
            let Some(raw) = import.get("skins", key) else {
                continue;
            };
            found = true;
            let result = if key == "skin_auto_adapt" {
                crate::skins::parse_bool(raw)
                    .ok_or_else(|| io::Error::other("自动适配须为布尔值"))
                    .map(|value| candidate.auto_adapt = value)
            } else {
                imported_directory(&import.source, raw).map(|path| {
                    if key == "skin_name_dark_mode" {
                        candidate.dark_directory = Some(path);
                    } else {
                        candidate.light_directory = Some(path);
                    }
                })
            };
            results.push((key, result.err().map(|e| e.to_string())));
        }
        if !found {
            return Ok(false);
        }
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的导入记录不存在"))?;
        native.save(&candidate)?;
        for entry in &mut import.entries {
            if entry.effective() && entry.section == "skins" {
                if let Some((_, error)) = results.iter().find(|(key, _)| *key == entry.key) {
                    entry.status = error.as_ref().map_or_else(
                        || "已保存主题皮肤选择；资源由浮窗载入，缺失或无效时保留原外观，可修改目录修复".into(),
                        |error| format!("未生效：{error}；原名称已保留，可在皮肤设置修复"));
                }
            }
        }
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            fs::remove_file(native.path()).map_err(|rollback| {
                io::Error::other(format!("{error}；撤回主题皮肤设置失败：{rollback}"))
            })?;
            return Err(error);
        }
        Ok(true)
    }
    /// Activates only an already authorized retained snapshot, when no native skin choice exists.
    /// # Errors
    /// Returns validation/save failures; the source path is never reopened.
    pub fn promote_retained_skins(&self) -> io::Result<bool> {
        let native = SkinSettingsStore::new(&self.root);
        if native.path().try_exists()? {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let (candidate, keys) = skin_candidate(&import, &SkinSettings::default());
        if keys.is_empty() {
            return Ok(false);
        }
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的导入记录不存在"))?;
        native.save(&candidate)?;
        for entry in &mut import.entries {
            if entry.effective() && keys.contains(&(entry.section.clone(), entry.key.clone())) {
                entry.status = "已应用并保存：皮肤（保留快照；资源缺失时请重新选择目录）".into();
            }
        }
        receipt["skins_baseline"] = json!(candidate);
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            fs::remove_file(native.path()).map_err(|rollback| {
                io::Error::other(format!("{error}；撤回皮肤设置失败：{rollback}"))
            })?;
            return Err(error);
        }
        Ok(true)
    }
    /// Applies newly supported process bindings from an already authorized import.
    /// The original source is never reopened. A changed native display group wins.
    /// # Errors
    /// Reports native/receipt failures; native settings are restored if the receipt fails.
    pub fn promote_retained_process_display(&self) -> io::Result<bool> {
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let pending = import.entries.iter().any(|entry| {
            entry.effective()
                && entry.section == "task_bar"
                && entry.key == "plugin_display_item"
                && entry.status.starts_with("未生效")
                && entry
                    .value
                    .split(',')
                    .map(str::trim)
                    .any(|id| matches!(id, "SpdUp01" | "SpdDn01"))
        });
        if !pending {
            return Ok(false);
        }
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的配置导入记录不存在"))?;
        let data = UserData::open_at(&self.root)?;
        let native = SettingsStore::new(&data);
        let loaded = native.load().map_err(io::Error::other)?;
        let current = loaded.settings;
        if receipt.get("display_baseline") != Some(&display_value(&current)) {
            return Ok(false);
        }
        let Some(items) = import.process_items(current.items()) else {
            return Ok(false);
        };
        let candidate = current.with_items(items).map_err(io::Error::other)?;
        native.save(&candidate).map_err(io::Error::other)?;
        for entry in &mut import.entries {
            if entry.effective()
                && entry.section == "task_bar"
                && entry.key == "plugin_display_item"
            {
                let partial = entry.value.split(',').map(str::trim).any(|id| match id {
                    "" | "SpdUp01" | "SpdDn01" => false,
                    "TransparentArea" => {
                        receipt["ranking_options_baseline"]["transparent_area"] != true
                    }
                    _ => true,
                });
                entry.status = if partial {
                    "部分应用：进程监控项已应用；其余插件未生效，原值已保留"
                } else {
                    "已应用并保存：进程任务栏（保留快照）"
                }
                .into();
            }
        }
        receipt["display_baseline"] = display_value(&candidate);
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            let restored = if loaded.used_defaults {
                fs::remove_file(native.path())
            } else {
                native.save(&current).map_err(io::Error::other)
            };
            if let Err(rollback) = restored {
                return Err(at_context(
                    format!("进程设置激活记录未保存，且原显示设置无法恢复：{rollback}"),
                    error,
                ));
            }
            return Err(at_context(
                "进程设置激活记录未保存；原显示设置已恢复，可重试".into(),
                error,
            ));
        }
        Ok(true)
    }
    /// Activates only the confirmed snapshot's exact fixed-Lite tray ordinals. A native file wins.
    /// # Errors
    /// Reports durable native/receipt failures; never reopens or writes the original source path.
    pub fn promote_retained_tray(&self) -> io::Result<bool> {
        let native = TrayStore::new(&self.root);
        let native_exists = native.path().try_exists()?;
        if native_exists {
            native.load()?;
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let mut candidate = TraySettings::default();
        let mut mapped = false;
        let mut changed = false;
        for entry in &mut import.entries {
            if !entry.effective()
                || entry.section != "config"
                || !matches!(
                    entry.key.as_str(),
                    "notify_icon_selected" | "notify_icon_auto_adapt" | "show_notify_icon"
                )
            {
                continue;
            }
            let valid = match entry.key.as_str() {
                "notify_icon_selected" => entry
                    .value
                    .parse::<u8>()
                    .ok()
                    .filter(|index| *index < 6)
                    .is_some_and(|index| {
                        if let Ok(selected) =
                            TraySettings::new(index, candidate.auto_adapt, candidate.show)
                        {
                            candidate = selected;
                            true
                        } else {
                            false
                        }
                    }),
                "notify_icon_auto_adapt" => parse_bool(&entry.value).is_some_and(|value| {
                    candidate.auto_adapt = value;
                    true
                }),
                "show_notify_icon" => parse_bool(&entry.value).is_some_and(|value| {
                    candidate.show = value;
                    true
                }),
                _ => false,
            };
            // Validation describes the retained source independently of native precedence. A
            // switch imported earlier may create the native file while this old index is invalid.
            let status = if !valid {
                "失败：托盘序号须为 0–5，开关须为布尔值；原值保留"
            } else if native_exists {
                if entry.status.starts_with("已保存选择：托盘") {
                    continue;
                }
                "未生效：已有新版托盘选择；原值保留"
            } else {
                mapped = true;
                "已保存选择：托盘；实际显示受恢复入口保护，Shell结果见运行诊断"
            };
            changed |= entry.status != status;
            entry.status = status.into();
        }
        if !changed {
            return Ok(false);
        }
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的配置导入记录不存在"))?;
        if mapped {
            native.save(candidate)?;
            receipt["tray_baseline"] = json!(candidate);
        }
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            if mapped {
                fs::remove_file(native.path()).map_err(|rollback| {
                    io::Error::other(format!("{error}; tray rollback: {rollback}"))
                })?;
            }
            return Err(error);
        }
        Ok(mapped)
    }

    /// Activates ticket16's retained floating preferences once this feature is available.
    /// An existing native file takes precedence, including newer user choices. The original
    /// source path is never reopened; only the previously authorized import snapshot is used.
    /// # Errors
    /// Returns native/receipt persistence failures; an absent native file allows a later retry.
    pub fn promote_retained_floating(&self) -> io::Result<bool> {
        let native = FloatingSettingsStore::new(&self.root);
        if native.path().try_exists()? {
            return self.promote_retained_floating_preferences();
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let (candidate, keys) = import.floating_candidate(&FloatingSettings::default());
        if keys.is_empty() {
            return self.promote_retained_floating_preferences();
        }
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的配置导入记录不存在"))?;
        native
            .save(&candidate)
            .map_err(|error| at_context(format!("无法激活 {}", native.path().display()), error))?;
        for entry in &mut import.entries {
            if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = "已应用并保存：主悬浮窗（保留快照）".into();
            }
        }
        receipt["floating_baseline"] = floating_value(&candidate);
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            // This activation created the file only after proving it was absent. Restore
            // that state if the receipt fails, so startup can retry the same retained snapshot.
            if let Err(rollback) = fs::remove_file(native.path()) {
                return Err(at_context(
                    format!("保留设置激活状态保存失败，且新建悬浮窗文件无法撤回：{rollback}"),
                    error,
                ));
            }
            return Err(at_context(
                "保留设置激活状态未能保存；新建悬浮窗设置已撤回，可重试".into(),
                error,
            ));
        }
        self.promote_retained_floating_preferences()?;
        Ok(true)
    }
    fn promote_retained_floating_preferences(&self) -> io::Result<bool> {
        let Some(import) = self.retained()? else {
            return Ok(false);
        };
        let mut receipt = self
            .document()?
            .ok_or_else(|| io::Error::other("保留的配置导入记录不存在"))?;
        let store = FloatingSettingsStore::new(&self.root);
        let existed = store.path().try_exists()?;
        let previous = store.load()?;
        let mut entries = import.entries.clone();
        let applied = self.apply_floating_preferences(&import, &mut entries)?;
        if !applied && receipt["entries"] == entries_value(&entries) {
            return Ok(false);
        }
        receipt["entries"] = entries_value(&entries);
        if let Err(error) = self.write(&receipt) {
            if applied {
                let rollback = if existed {
                    store.save(&previous)
                } else {
                    fs::remove_file(store.path())
                };
                if let Err(rollback) = rollback {
                    return Err(at_context(
                        format!("浮窗偏好收据保存失败，设置撤回也失败：{rollback}"),
                        error,
                    ));
                }
            }
            return Err(error);
        }
        Ok(applied)
    }
    // The optional fields remain None in pre-50 native files, including DPI/position saves.
    // A concrete native choice always wins over a retained legacy value, independently
    // of the older floating group and its position/style import baseline.
    fn apply_floating_preferences(
        &self,
        import: &HostSettingsImport,
        entries: &mut [ImportedPreference],
    ) -> io::Result<bool> {
        let store = FloatingSettingsStore::new(&self.root);
        let mut candidate = store.load()?;
        let mut keys = Vec::new();
        let opacity = import
            .get("config", "transparency")
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|v| crate::floating::OPACITY_CHOICES.contains(v));
        let bounds = import
            .get("config", "alow_out_of_border")
            .and_then(parse_bool);
        if candidate.opacity.is_none() {
            if let Some(v) = opacity {
                candidate.opacity = Some(v);
                keys.push("transparency");
            }
        }
        if candidate.allow_outside.is_none() {
            if let Some(v) = bounds {
                candidate.allow_outside = Some(v);
                keys.push("alow_out_of_border");
            }
        }
        if !keys.is_empty() {
            store.save(&candidate).map_err(|error| {
                at_context(format!("无法保存 {}", store.path().display()), error)
            })?;
        }
        for entry in entries {
            if entry.effective()
                && entry.section == "config"
                && matches!(entry.key.as_str(), "transparency" | "alow_out_of_border")
            {
                if keys.contains(&entry.key.as_str()) {
                    entry.status = "已应用并保存：悬浮窗不透明度与越界选择".into();
                } else if ((entry.key == "transparency" && opacity.is_some())
                    || (entry.key == "alow_out_of_border" && bounds.is_some()))
                    && (!entry
                        .status
                        .starts_with("已应用并保存：悬浮窗不透明度与越界选择")
                        || (entry.key == "transparency" && candidate.opacity != opacity)
                        || (entry.key == "alow_out_of_border" && candidate.allow_outside != bounds))
                {
                    entry.status = "未生效：保留新版悬浮窗明确选择；原值已保留".into();
                }
            }
        }
        Ok(!keys.is_empty())
    }
    /// Activates newly supported taskbar appearance from the confirmed retained snapshot.
    /// Existing native appearance always wins; later shared unit choices remain inherited.
    /// # Errors
    /// Reports native/receipt failures without reopening or changing the legacy source file.
    pub fn promote_retained_appearance(&self) -> io::Result<bool> {
        let native = AppearanceStore::new(&self.root);
        if native.path().try_exists()? {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let mut receipt = self.document()?.ok_or_else(|| {
            io::Error::other(l10n::text(
                "ui.retained_settings_import_record_does_not_exist",
            ))
        })?;
        let data = UserData::open_at(&self.root)?;
        let display_store = SettingsStore::new(&data);
        let display = display_store.load().map_err(io::Error::other)?.settings;
        let current = Appearance::default();
        let (mut candidate, mut owned_keys) = appearance_candidate(&import, &current);
        let protected = protect_inherited_appearance_units(
            Some(&receipt),
            ReimportPolicy::PreserveChanges,
            &display,
            &current,
            &mut candidate,
            &mut owned_keys,
            display_store.path().try_exists()?,
        );
        let keys: Vec<_> = owned_keys
            .iter()
            .map(|(section, key)| (section.as_str(), key.as_str()))
            .collect();
        if keys.is_empty() {
            mark_protected_appearance_units(&mut import.entries, &protected);
            let entries = entries_value(&import.entries);
            if receipt["entries"] != entries {
                receipt["entries"] = entries;
                self.write(&receipt)?;
            }
            return Ok(false);
        }
        native.save(&candidate)?;
        for entry in &mut import.entries {
            if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = "已应用并保存：任务栏外观（保留快照）".into();
            }
        }
        mark_partial_appearance_colors(&mut import.entries, &keys);
        mark_protected_appearance_units(&mut import.entries, &protected);
        receipt["appearance_baseline"] = json!(candidate);
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            if let Err(rollback) = fs::remove_file(native.path()) {
                return Err(at_context(
                    l10n::format(
                        "ui.could_not_save_retained_taskbar_appearance_status_or_remove_the_newly_created_file",
                        &[&rollback.to_string()],
                    ),
                    error,
                ));
            }
            return Err(at_context(
                l10n::text("ui.could_not_save_retained_taskbar_appearance_status_the_new_settings_were_removed_and_can").into(),
                error,
            ));
        }
        Ok(true)
    }

    /// Applies newly supported total/today selection from the confirmed snapshot.
    /// A missing receipt baseline or any later native display change keeps native choices.
    /// # Errors
    /// Reports native/receipt failures and restores settings when receipt persistence fails.
    pub fn promote_retained_total_today_display(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        if import
            .get("task_bar", "tbar_display_item")
            .and_then(|value| value.parse::<u32>().ok())
            .is_none_or(|mask| mask & ((1 << 10) | (1 << 12)) == 0)
        {
            return Ok(false);
        }
        let data = UserData::open_at(&self.root)?;
        let native = SettingsStore::new(&data);
        let loaded = native.load().map_err(io::Error::other)?;
        let current = loaded.settings;
        if receipt.get("display_baseline") != Some(&display_value(&current)) {
            return Ok(false);
        }
        let mut entries = import.entries.clone();
        import.entries.retain(|entry| {
            entry.section == "task_bar"
                && matches!(entry.key.as_str(), "tbar_display_item" | "item_order")
        });
        let (candidate, mapped) = import.display_candidate(&current);
        if candidate == current {
            return Ok(false);
        }
        native.save(&candidate).map_err(io::Error::other)?;
        for entry in &mut entries {
            if entry.effective() && mapped.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = if partial_display_entry(entry) {
                    "部分应用：可用监控项已应用；其余项目或序号未生效，原值已保留"
                } else {
                    "已应用：显示设置"
                }
                .into();
            }
        }
        receipt["display_baseline"] = display_value(&candidate);
        receipt["entries"] = entries_value(&entries);
        if let Err(error) = self.write(&receipt) {
            let restored = if loaded.used_defaults {
                fs::remove_file(native.path())
            } else {
                native.save(&current).map_err(io::Error::other)
            };
            if let Err(rollback) = restored {
                return Err(at_context(
                    l10n::format(
                        "ui.display_activation_receipt_could_not_be_saved_and_the_previous_display_settings_could_no",
                        &[&rollback.to_string()],
                    ),
                    error,
                ));
            }
            return Err(at_context(
                l10n::text("ui.display_activation_receipt_could_not_be_saved_previous_display_settings_were_restored_re").into(),
                error,
            ));
        }
        Ok(true)
    }

    /// Fills only total/today appearance slots authorized by the retained baseline.
    /// Existing nine-slot baselines use the same additive decoding as native settings.
    /// # Errors
    /// Reports native/receipt failures and restores appearance when receipt persistence fails.
    pub fn promote_retained_total_today_appearance(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let native = AppearanceStore::new(&self.root);
        let existed = native.path().try_exists()?;
        let current = native.load()?;
        if !baseline_matches(
            "appearance_baseline",
            receipt.get("appearance_baseline"),
            &json!(current),
        ) {
            return Ok(false);
        }
        let mut entries = import.entries.clone();
        import.entries.retain(|entry| {
            (entry.section == "task_bar"
                && matches!(
                    entry.key.as_str(),
                    "total_speed_string" | "today_traffic_string" | "task_bar_text_color"
                ))
                || (entry.section == "taskbar_default_style" && entry.key.ends_with("text_color"))
        });
        let (mapped, owned_keys) = appearance_candidate(&import, &current);
        let keys: Vec<_> = owned_keys
            .iter()
            .map(|(section, key)| (section.as_str(), key.as_str()))
            .collect();
        if keys.is_empty() {
            return Ok(false);
        }
        let mut candidate = current.clone();
        for (index, _) in MonitorItem::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, MonitorItem::TotalSpeed | MonitorItem::TodayTraffic))
        {
            candidate.items[index] = mapped.items[index].clone();
            candidate.colors.items[index] = mapped.colors.items[index];
            for (preset, source) in candidate.presets.iter_mut().zip(&mapped.presets) {
                preset.items[index] = source.items[index];
            }
        }
        for entry in &mut entries {
            if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = "已应用并保存：任务栏外观（保留快照）".into();
            }
        }
        mark_partial_appearance_colors(&mut entries, &keys);
        let changed = candidate != current;
        let updated_entries = entries_value(&entries);
        if !changed && receipt["entries"] == updated_entries {
            return Ok(false);
        }
        if changed {
            native.save(&candidate)?;
        }
        receipt["appearance_baseline"] = json!(candidate);
        receipt["entries"] = updated_entries;
        if let Err(error) = self.write(&receipt) {
            if changed {
                let restored = if existed {
                    native.save(&current)
                } else {
                    fs::remove_file(native.path())
                };
                if let Err(rollback) = restored {
                    return Err(at_context(
                        l10n::format(
                            "ui.appearance_activation_receipt_could_not_be_saved_and_the_previous_appearance_settings_co",
                            &[&rollback.to_string()],
                        ),
                        error,
                    ));
                }
            }
            return Err(at_context(
                l10n::text("ui.appearance_activation_receipt_could_not_be_saved_previous_appearance_settings_were_resto").into(),
                error,
            ));
        }
        Ok(true)
    }
    #[must_use]
    pub fn new(data: &UserData) -> Self {
        Self {
            root: data.root().to_owned(),
        }
    }
    fn path(&self) -> PathBuf {
        self.root.join("host-settings-import.json")
    }

    /// Applies newly supported disk preferences from the retained import, only when
    /// the display group still equals its last import receipt. Never reopens the source.
    /// # Errors
    /// Reports native or receipt persistence errors; a receipt failure restores the native settings.
    pub fn promote_retained_disk_display(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let data = UserData::open_at(&self.root)?;
        let store = SettingsStore::new(&data);
        let current = store.load().map_err(io::Error::other)?.settings;
        if receipt.get("display_baseline") != Some(&display_value(&current)) {
            return Ok(false);
        }
        let has_pending_disk = import
            .get("task_bar", "tbar_display_item")
            .and_then(|value| value.parse::<u32>().ok())
            .is_some_and(|mask| mask & (1 << 9) != 0)
            && !current.items().contains(&MonitorItem::Disk);
        let has_pending_total = import.entries.iter().any(|entry| {
            entry.effective()
                && entry.section == "general"
                && entry.key == "hard_disk_name"
                && entry.value == "_Total"
                && entry.status.starts_with("未生效")
        });
        if !has_pending_disk && !has_pending_total {
            return Ok(false);
        }
        let mut entries = import.entries.clone();
        import.entries.retain(|entry| {
            matches!(
                (entry.section.as_str(), entry.key.as_str()),
                ("task_bar", "tbar_display_item" | "item_order") | ("general", "hard_disk_name")
            )
        });
        let (candidate, mapped) = import.display_candidate(&current);
        store.save(&candidate).map_err(io::Error::other)?;
        for entry in &mut entries {
            if entry.effective() && mapped.contains(&(entry.section.as_str(), entry.key.as_str())) {
                let partial = entry.section == "task_bar" && partial_display_entry(entry);
                entry.status = if partial {
                    "部分应用：磁盘等可用监控项已应用；其余项目或序号未生效，原值保留"
                } else {
                    "已应用并保存：磁盘监控已实现后应用保留值"
                }
                .into();
            }
        }
        receipt["entries"] = entries_value(&entries);
        receipt["display_baseline"] = display_value(&candidate);
        if let Err(error) = self.write(&receipt) {
            return match store.save(&current) {
                Ok(()) => Err(at_context(
                    "保留磁盘设置的导入状态未保存；已恢复新版原值".into(),
                    error,
                )),
                Err(rollback) => Err(io::Error::other(format!(
                    "导入状态保存失败：{error}；恢复显示设置失败：{rollback}"
                ))),
            };
        }
        Ok(true)
    }

    /// Describes actual source values and affected settings without modifying either store.
    /// # Errors
    /// Reports unreadable native settings or import receipts before confirmation.
    #[allow(
        clippy::too_many_lines,
        reason = "one preview compares the concrete groups and their per-entry import outcomes"
    )]
    pub fn preview(
        &self,
        import: &HostSettingsImport,
        policy: ReimportPolicy,
    ) -> io::Result<String> {
        let prior = self.document()?;
        let data = UserData::open_at(&self.root)?;
        let display_store = SettingsStore::new(&data);
        let current = display_store.load().map_err(io::Error::other)?.settings;
        let (candidate, display_keys) = import.display_candidate(&current);
        let appearance_store = AppearanceStore::new(&self.root);
        let has_native_appearance = appearance_store.path().try_exists()?;
        let appearance = appearance_store.load()?;
        let (mut appearance_candidate, mut appearance_owned_keys) =
            appearance_candidate(import, &appearance);
        let appearance_protected = protect_inherited_appearance_units(
            prior.as_ref(),
            policy,
            &current,
            &appearance,
            &mut appearance_candidate,
            &mut appearance_owned_keys,
            display_store.path().try_exists()?,
        );
        let appearance_keys = appearance_owned_keys
            .iter()
            .map(|(section, key)| (section.as_str(), key.as_str()))
            .collect();
        let notifications = NotificationSettings::load(&self.root)?;
        let (notification_candidate, notification_keys) =
            import.notification_candidate(&notifications);
        let updates = UpdateSettings::load(&self.root)?;
        let floating_store = FloatingSettingsStore::new(&self.root);
        let floating = floating_store.load().map_err(|error| {
            at_context(
                format!("无法读取 {}", floating_store.path().display()),
                error,
            )
        })?;
        let (floating_candidate, floating_keys) = import.floating_candidate(&floating);
        let ranking = ProcessRankingSettings::load(&self.root)?;
        let (ranking_candidate, ranking_keys) = import.ranking_candidate(&ranking);
        let skins = SkinSettingsStore::new(&self.root).load()?;
        let (skin_candidate, skin_keys) = skin_candidate(import, &skins);
        let skin_keys = skin_keys
            .iter()
            .map(|(s, k)| (s.as_str(), k.as_str()))
            .collect();
        let update = import
            .get("general", "check_update_when_start")
            .and_then(parse_bool);
        let login = LoginSettings::load(&self.root)?;
        let auto_run = import.get("general", "auto_run").and_then(parse_bool);
        let language_store = LanguageStore::new(&self.root);
        let language = language_store.load()?;
        let has_native_language = language_store.path().try_exists()?;
        let language_candidate = import
            .get("general", "language")
            .and_then(|raw| LanguageSettings::from_legacy(raw).ok());
        let groups = [
            (
                "ui.taskbar_appearance",
                "appearance_baseline",
                json!(appearance),
                appearance_description(&appearance),
                appearance_description(&appearance_candidate),
                appearance_keys,
            ),
            (
                "ui.unified_language_next_start",
                "language_baseline",
                json!(language),
                language.requested().to_owned(),
                language_candidate
                    .as_ref()
                    .unwrap_or(&language)
                    .requested()
                    .to_owned(),
                language_candidate
                    .as_ref()
                    .map_or_else(Vec::new, |_| vec![("general", "language")]),
            ),
            (
                "ui.transparent_ranking_area_and_native_tooltips",
                "ranking_options_baseline",
                ranking_options_value(&ranking),
                ranking_options_description(&ranking),
                ranking_options_description(&ranking_candidate),
                ranking_keys,
            ),
            (
                "皮肤",
                "skins_baseline",
                json!(skins),
                format!("{skins:?}"),
                format!("{skin_candidate:?}；资源目录不存在时须在皮肤设置重新选择"),
                skin_keys,
            ),
            (
                "ui.login_startup_current_user_register_after_confirmation",
                "login_baseline",
                json!(login.login_startup_enabled),
                login.login_startup_enabled.to_string(),
                auto_run.unwrap_or(login.login_startup_enabled).to_string(),
                auto_run.map_or_else(Vec::new, |_| vec![("general", "auto_run")]),
            ),
            (
                "ui.main_floating_window",
                "floating_baseline",
                floating_value(&floating),
                floating_description(&floating),
                floating_description(&floating_candidate),
                floating_keys,
            ),
            (
                "ui.display_settings",
                "display_baseline",
                display_value(&current),
                display_description(&current),
                display_description(&candidate),
                display_keys,
            ),
            (
                "流量与内存提醒",
                "notifications_baseline",
                notification_value(&notifications),
                notification_description(&notifications),
                notification_description(&notification_candidate),
                notification_keys,
            ),
            (
                "ui.check_for_updates_at_startup_3",
                "updates_baseline",
                json!(updates.check_at_startup),
                format!("{}", updates.check_at_startup),
                format!("{}", update.unwrap_or(updates.check_at_startup)),
                update.map_or_else(Vec::new, |_| vec![("general", "check_update_when_start")]),
            ),
        ];
        let mut entries = import.entries.clone();
        let mut lines = vec![
            import.summary(),
            if prior.is_some() {
                l10n::text("ui.reimport_by_default_preserve_setting_groups_changed_since_the_previous_import").into()
            } else {
                l10n::text("ui.first_import_confirmation_will_replace_the_native_settings_listed_below_other_settings_a").into()
            },
        ];
        for (name, key, current, before, after, keys) in groups {
            if keys.is_empty() {
                continue;
            }
            let preserve = (prior.is_some() || (key == "language_baseline" && has_native_language))
                && policy == ReimportPolicy::PreserveChanges
                && !(key == "login_baseline"
                    && prior.as_ref().and_then(|v| v.get(key)).is_none()
                    && !self.root.join("login-settings.json").exists())
                && !(key == "ranking_options_baseline"
                    && prior.as_ref().and_then(|v| v.get(key)).is_none()
                    && !self.has_ranking_area_choice()?)
                && !(key == "appearance_baseline"
                    && prior.as_ref().and_then(|value| value.get(key)).is_none()
                    && !has_native_appearance)
                && !baseline_matches(key, prior.as_ref().and_then(|v| v.get(key)), &current);
            lines.push(if preserve {
                l10n::format(
                    "ui.preserve_native_changes_current_source_suggests",
                    &[l10n::text(name), &before, &after],
                )
            } else {
                l10n::format(
                    "ui.current_after_confirmation",
                    &[l10n::text(name), &before, &after],
                )
            });
            for entry in &mut entries {
                if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str()))
                {
                    entry.status = if preserve {
                        "未生效：保留新版修改"
                    } else {
                        "确认后应用可用值；其余值保留为未生效"
                    }
                    .into();
                }
            }
        }
        for entry in &mut entries {
            if !entry.effective() || entry.section != "config" {
                continue;
            }
            let preference = match entry.key.as_str() {
                "transparency"
                    if entry
                        .value
                        .parse::<u8>()
                        .is_ok_and(|v| crate::floating::OPACITY_CHOICES.contains(&v)) =>
                {
                    Some((
                        "ui.floating_window_opacity",
                        floating.opacity.is_some(),
                        format!("{}%", floating.opacity.unwrap_or(100)),
                        format!("{}%", entry.value),
                    ))
                }
                "alow_out_of_border" if parse_bool(&entry.value).is_some() => Some((
                    "ui.allow_floating_window_outside_screen_bounds",
                    floating.allow_outside.is_some(),
                    floating.allow_outside.unwrap_or(false).to_string(),
                    entry.value.clone(),
                )),
                _ => None,
            };
            if let Some((name, protected, before, after)) = preference {
                lines.push(l10n::format(
                    if protected {
                        "ui.keep_the_explicit_native_choice_current_source_suggests"
                    } else {
                        "ui.current_after_confirmation"
                    },
                    &[l10n::text(name), &before, &after],
                ));
                entry.status = if protected {
                    "未生效：保留新版悬浮窗明确选择；原值已保留"
                } else {
                    "确认后应用可用值；其余值保留为未生效"
                }
                .into();
            }
        }
        let shortcuts = ShortcutStore::new(&self.root);
        for host in Host::ALL {
            let current = shortcuts.load(host)?;
            let (candidate, keys) = shortcut_candidate(import, host, &current, &mut entries);
            if keys.is_empty() {
                continue;
            }
            let preserve = policy == ReimportPolicy::PreserveChanges
                && (shortcuts.has_native_choice(host)?
                    || (shortcuts.path(host).try_exists()?
                        && prior.as_ref().and_then(|value| value.get(host.baseline()))
                            != Some(&json!(current))));
            lines.push(format!(
                "[{}] 双击动作：{} → {}；{}",
                host.section(),
                current.action.label(),
                candidate.action.label(),
                if preserve {
                    "保留新版修改"
                } else {
                    "确认后保存；仅显式双击时执行"
                }
            ));
            if preserve {
                for entry in &mut entries {
                    if keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                        entry.status = "未生效：保留新版双击动作选择".into();
                    }
                }
            }
        }
        if policy == ReimportPolicy::ReplaceChanges {
            lines.push(l10n::text("ui.replacement_selected_replace_eligible_native_changes_explicit_floating_window_opacity_an").into());
        }
        mark_protected_appearance_units(&mut entries, &appearance_protected);
        lines.extend(entries.iter().map(|entry| {
            format!(
                "[{}] {} = {} — {}",
                entry.section,
                entry.key,
                entry.value,
                status_text(&entry.status)
            )
        }));
        Ok(lines.join("\r\n"))
    }

    /// # Errors
    /// Returns the retained source snapshot or reports damaged/unsupported import metadata.
    pub fn retained(&self) -> io::Result<Option<HostSettingsImport>> {
        let Some(value) = self.document()? else {
            return Ok(None);
        };
        let invalid =
            || io::Error::other(format!("{}：保留的配置导入格式无效", self.path().display()));
        let bytes = value["source_bytes"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or_else(invalid)
            })
            .collect::<io::Result<Vec<_>>>()?;
        let entries = value["entries"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|v| {
                Ok(ImportedPreference {
                    section: v["section"].as_str().ok_or_else(invalid)?.into(),
                    key: v["key"].as_str().ok_or_else(invalid)?.into(),
                    value: v["value"].as_str().ok_or_else(invalid)?.into(),
                    status: v["status"].as_str().ok_or_else(invalid)?.into(),
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Some(HostSettingsImport {
            source: PathBuf::from(value["source"].as_str().ok_or_else(invalid)?),
            source_bytes: bytes,
            encoding: value["encoding"].as_str().ok_or_else(invalid)?.into(),
            entries,
        }))
    }
    fn document(&self) -> io::Result<Option<Value>> {
        let bytes = match fs::read(self.path()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(at_context(format!("无法读取 {}", self.path().display()), e)),
        };
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| {
            at_context(
                format!("无法解析 {}", self.path().display()),
                io::Error::other(e),
            )
        })?;
        if value["version"] != 1 {
            return Err(io::Error::other(format!(
                "{}：不支持的配置导入版本",
                self.path().display()
            )));
        }
        Ok(Some(value))
    }

    /// Commits only a user-confirmed snapshot. Later native changes are kept by default.
    /// Login startup is saved as a desired preference with registration pending;
    /// the native confirmed-import entry point supplies `commit_with_login_registration`.
    /// # Errors
    /// Retention/save failures identify source and destination; original data is never written.
    pub fn commit(
        &self,
        import: &HostSettingsImport,
        policy: ReimportPolicy,
    ) -> io::Result<SettingsImportResult> {
        self.commit_inner(import, policy, None)
    }
    /// Commits a confirmed native import and applies its login group at the same
    /// explicit registration boundary as the native login settings action.
    /// # Errors
    /// Reports read/retention errors; per-group application failures remain in the receipt.
    pub fn commit_with_login_registration(
        &self,
        import: &HostSettingsImport,
        policy: ReimportPolicy,
        startup: &LoginStartup,
        executable: &Path,
    ) -> io::Result<SettingsImportResult> {
        self.commit_inner(import, policy, Some((startup, executable)))
    }
    fn commit_inner(
        &self,
        import: &HostSettingsImport,
        policy: ReimportPolicy,
        registration: Option<(&LoginStartup, &Path)>,
    ) -> io::Result<SettingsImportResult> {
        self.commit_snapshot(import, policy, registration)
            .map_err(|error| {
                at_context(
                    format!(
                        "配置来源 {}；目标 {}",
                        import.source.display(),
                        self.root.display()
                    ),
                    error,
                )
            })
    }
    #[allow(
        clippy::too_many_lines,
        reason = "retain one selected snapshot before sequential feature saves and their durable outcomes"
    )]
    fn commit_snapshot(
        &self,
        import: &HostSettingsImport,
        policy: ReimportPolicy,
        registration: Option<(&LoginStartup, &Path)>,
    ) -> io::Result<SettingsImportResult> {
        let data = UserData::open_at(&self.root)?;
        let store = SettingsStore::new(&data);
        let current = store.load().map_err(io::Error::other)?.settings;
        let (candidate, mapped) = import.display_candidate(&current);
        let appearance_store = AppearanceStore::new(&self.root);
        let appearance = appearance_store.load()?;
        let (mut appearance_candidate, mut appearance_owned_keys) =
            appearance_candidate(import, &appearance);
        let notifications = NotificationSettings::load(&self.root)?;
        let (notification_candidate, notification_keys) =
            import.notification_candidate(&notifications);
        let updates = UpdateSettings::load(&self.root)?;
        let floating_store = FloatingSettingsStore::new(&self.root);
        let floating = floating_store.load().map_err(|error| {
            at_context(
                format!("无法读取 {}", floating_store.path().display()),
                error,
            )
        })?;
        let (floating_candidate, floating_keys) = import.floating_candidate(&floating);
        let ranking = ProcessRankingSettings::load(&self.root)?;
        let (ranking_candidate, ranking_keys) = import.ranking_candidate(&ranking);
        let skin_store = SkinSettingsStore::new(&self.root);
        let skins = skin_store.load()?;
        let (skin_candidate, skin_keys) = skin_candidate(import, &skins);
        let skin_keys: Vec<_> = skin_keys
            .iter()
            .map(|(s, k)| (s.as_str(), k.as_str()))
            .collect();
        let mut update_candidate = updates.clone();
        let mut update_keys = Vec::new();
        if let Some(v) = import
            .get("general", "check_update_when_start")
            .and_then(parse_bool)
        {
            update_candidate.check_at_startup = v;
            update_keys.push(("general", "check_update_when_start"));
        }
        let prior = self.document()?;
        let appearance_protected = protect_inherited_appearance_units(
            prior.as_ref(),
            policy,
            &current,
            &appearance,
            &mut appearance_candidate,
            &mut appearance_owned_keys,
            store.path().try_exists()?,
        );
        let appearance_keys: Vec<_> = appearance_owned_keys
            .iter()
            .map(|(section, key)| (section.as_str(), key.as_str()))
            .collect();
        let language_store = LanguageStore::new(&self.root);
        let language = language_store.load()?;
        let has_native_language = language_store.path().try_exists()?;
        let language_candidate = import
            .get("general", "language")
            .and_then(|raw| LanguageSettings::from_legacy(raw).ok());
        let language_keys = if language_candidate.is_some() {
            vec![("general", "language")]
        } else {
            Vec::new()
        };
        let login = LoginSettings::load(&self.root)?;
        let mut login_candidate = login;
        let mut login_keys = Vec::new();
        if let Some(enabled) = import.get("general", "auto_run").and_then(parse_bool) {
            login_candidate.login_startup_enabled = enabled;
            login_keys.push(("general", "auto_run"));
        }
        let baseline = prior
            .as_ref()
            .and_then(|v| v.get("display_baseline"))
            .filter(|v| !v.is_null());
        let preserve = prior.is_some()
            && policy == ReimportPolicy::PreserveChanges
            && baseline != Some(&display_value(&current));
        // An older receipt with no known baseline cannot authorize a later
        // automatic activation merely because a Preserve reimport was attempted.
        let retained_display_baseline = baseline.cloned().unwrap_or_else(|| {
            if prior.is_some() {
                Value::Null
            } else {
                display_value(&current)
            }
        });
        let mut entries = import.entries.clone();
        for entry in &mut entries {
            if entry.effective() && mapped.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = if preserve {
                    "未生效：保留新版修改（显示设置组）；可勾选覆盖后再次导入"
                } else {
                    "待应用：显示设置"
                }
                .into();
            }
        }
        let mut value = json!({"version":1,"source":import.source.to_string_lossy(),"encoding":import.encoding,"source_bytes":import.source_bytes,"entries":entries_value(&entries), "display_baseline":retained_display_baseline, "notifications_baseline":prior.as_ref().and_then(|v| v.get("notifications_baseline")).cloned().unwrap_or_else(||notification_value(&notifications)), "updates_baseline":prior.as_ref().and_then(|v| v.get("updates_baseline")).cloned().unwrap_or_else(||json!(updates.check_at_startup))});
        value["login_baseline"] = prior
            .as_ref()
            .and_then(|v| v.get("login_baseline"))
            .cloned()
            .unwrap_or_else(|| {
                if prior.is_some() && self.root.join("login-settings.json").exists() {
                    Value::Null
                } else {
                    json!(login.login_startup_enabled)
                }
            });
        // A pre-floating receipt cannot authorize overwriting an existing native file.
        // Keep an unknown baseline unknown until an explicit replacement is selected.
        value["floating_baseline"] = match prior.as_ref().and_then(|v| v.get("floating_baseline")) {
            Some(baseline) => baseline.clone(),
            None if prior.is_some() && floating_store.path().try_exists()? => Value::Null,
            None => floating_value(&floating),
        };
        value["ranking_options_baseline"] = match prior
            .as_ref()
            .and_then(|v| v.get("ranking_options_baseline"))
        {
            Some(baseline) => baseline.clone(),
            None if prior.is_some() && self.has_ranking_area_choice()? => Value::Null,
            None => ranking_options_value(&ranking),
        };
        value["skins_baseline"] = match prior.as_ref().and_then(|v| v.get("skins_baseline")) {
            Some(baseline) => baseline.clone(),
            None if prior.is_some() && skin_store.path().try_exists()? => Value::Null,
            None => json!(skins),
        };
        value["language_baseline"] = match prior.as_ref().and_then(|v| v.get("language_baseline")) {
            Some(baseline) => baseline.clone(),
            None if has_native_language => Value::Null,
            None => json!(language),
        };
        value["appearance_baseline"] = match prior
            .as_ref()
            .and_then(|value| value.get("appearance_baseline"))
        {
            Some(baseline) => baseline.clone(),
            None if prior.is_some() && appearance_store.path().try_exists()? => Value::Null,
            None => json!(appearance),
        };
        self.write(&value)?;
        if !preserve && !mapped.is_empty() {
            store.save(&candidate).map_err(|e| {
                at_context(
                    format!("来源 {} 已保留，但显示设置未应用", import.source.display()),
                    io::Error::other(e),
                )
            })?;
            value["display_baseline"] = display_value(&candidate);
            for entry in &mut entries {
                if entry.status == "待应用：显示设置" {
                    let partial = entry.section == "task_bar"
                        && (partial_display_entry(entry)
                            || (entry.key == "plugin_display_item"
                                && entry.value.split(',').map(str::trim).any(|id| {
                                    !id.is_empty() && !matches!(id, "SpdUp01" | "SpdDn01")
                                })));
                    entry.status = if partial {
                        "部分应用：可用监控项已应用；其余项目或序号未生效，原值已保留"
                    } else {
                        "已应用：显示设置"
                    }
                    .into();
                }
            }
            value["entries"] = entries_value(&entries);
            self.write(&value)
                .map_err(|e| at_context("显示设置已保存，但导入状态未能保存".into(), e))?;
        }
        let (notifications_applied, notification_error) = apply_group(
            &mut value,
            &mut entries,
            "notifications_baseline",
            &notification_keys,
            prior.is_some(),
            policy,
            &notification_value(&notifications),
            notification_value(&notification_candidate),
            || notification_candidate.save(&self.root),
        );
        self.write(&value)
            .map_err(|e| at_context("提醒保存已尝试，但导入状态未能保存".into(), e))?;
        let (updates_applied, update_error) = apply_group(
            &mut value,
            &mut entries,
            "updates_baseline",
            &update_keys,
            prior.is_some(),
            policy,
            &json!(updates.check_at_startup),
            json!(update_candidate.check_at_startup),
            || update_candidate.save(&self.root),
        );
        self.write(&value)
            .map_err(|e| at_context("更新偏好保存已尝试，但导入状态未能保存".into(), e))?;
        let (login_applied, login_error) = apply_group(
            &mut value,
            &mut entries,
            "login_baseline",
            &login_keys,
            prior.is_some(),
            policy,
            &json!(login.login_startup_enabled),
            json!(login_candidate.login_startup_enabled),
            || {
                if let Some((startup, executable)) = registration {
                    login_candidate.apply(&self.root, startup, executable)
                } else {
                    login_candidate.save(&self.root)
                }
            },
        );
        if login_applied {
            let status = if let Some((startup, executable)) = registration {
                startup.status(login_candidate, executable).map_or_else(
                    |error| format!("已保存选择：实际登录注册状态待确认，读取失败：{error}"),
                    |status| format!("已应用并保存：{}", status.description()),
                )
            } else {
                "已保存选择：登录启动注册待在登录设置中明确应用；尚未写入 Run 项".to_owned()
            };
            for entry in &mut entries {
                if entry.effective() && entry.section == "general" && entry.key == "auto_run" {
                    entry.status.clone_from(&status);
                }
            }
            value["entries"] = entries_value(&entries);
        }
        self.write(&value)
            .map_err(|e| at_context("登录选择保存已尝试，但导入状态未能保存".into(), e))?;
        let (mut floating_applied, mut floating_error) = apply_group(
            &mut value,
            &mut entries,
            "floating_baseline",
            &floating_keys,
            prior.is_some(),
            policy,
            &floating_value(&floating),
            floating_value(&floating_candidate),
            || {
                floating_store.save(&floating_candidate).map_err(|error| {
                    at_context(
                        format!("无法保存 {}", floating_store.path().display()),
                        error,
                    )
                })
            },
        );
        match self.apply_floating_preferences(import, &mut entries) {
            Ok(applied) => floating_applied |= applied,
            Err(error) => {
                floating_error = windows_error(&error).or(floating_error);
                for entry in &mut entries {
                    if entry.effective()
                        && entry.section == "config"
                        && matches!(entry.key.as_str(), "transparency" | "alow_out_of_border")
                    {
                        entry.status = format!("失败：悬浮窗偏好未能保存：{error}；原值已保留");
                    }
                }
            }
        }
        value["entries"] = entries_value(&entries);
        self.write(&value)
            .map_err(|e| at_context("悬浮窗设置保存已尝试，但导入状态未能保存".into(), e))?;
        let (skins_applied, skin_error) = apply_group(
            &mut value,
            &mut entries,
            "skins_baseline",
            &skin_keys,
            prior.is_some(),
            policy,
            &json!(skins),
            json!(skin_candidate),
            || skin_store.save(&skin_candidate),
        );
        if skins_applied {
            for entry in &mut entries {
                if entry.effective()
                    && skin_keys.contains(&(entry.section.as_str(), entry.key.as_str()))
                {
                    entry.status =
                        "已保存：皮肤选择与覆盖；悬浮窗读取资源，缺失时可重新选择目录".into();
                }
            }
            value["entries"] = entries_value(&entries);
        }
        self.write(&value)
            .map_err(|e| at_context("皮肤设置保存已尝试，但导入状态未能保存".into(), e))?;
        // This exact host item ID is a concrete ranking preference. Keep the display
        // entry's other per-ID outcomes instead of declaring unknown plugins applied.
        let mut ranking_entries = entries.clone();
        let (ranking_options_applied, ranking_error) = apply_group(
            &mut value,
            &mut ranking_entries,
            "ranking_options_baseline",
            &ranking_keys,
            prior.is_some(),
            policy,
            &ranking_options_value(&ranking),
            ranking_options_value(&ranking_candidate),
            || ranking_candidate.save(&self.root),
        );
        let ranking_failed = ranking_entries
            .iter()
            .any(|entry| entry.status.starts_with("失败："));
        for entry in &mut entries {
            if entry.effective()
                && ranking_keys.contains(&(entry.section.as_str(), entry.key.as_str()))
            {
                let status = ranking_entries
                    .iter()
                    .find(|candidate| {
                        candidate.section == entry.section
                            && candidate.key == entry.key
                            && candidate.effective()
                    })
                    .map_or("未生效", |candidate| candidate.status.as_str());
                entry.status = if entry.key != "plugin_display_item" {
                    status.to_owned()
                } else if ranking_options_applied {
                    format!("部分应用：透明排行区域已应用；{}", entry.status)
                } else {
                    format!("{}；透明排行区域：{status}", entry.status)
                };
            }
        }
        value["entries"] = entries_value(&entries);
        self.write(&value).map_err(|error| {
            at_context("透明排行区域保存已尝试，但导入状态未能保存".into(), error)
        })?;
        let (language_applied, language_error) = if let Some(candidate) = language_candidate {
            apply_group(
                &mut value,
                &mut entries,
                "language_baseline",
                &language_keys,
                prior.is_some() || has_native_language,
                policy,
                &json!(language),
                json!(candidate),
                || language_store.save(&candidate),
            )
        } else {
            (false, None)
        };
        if language_applied {
            for entry in &mut entries {
                if entry.effective() && entry.section == "general" && entry.key == "language" {
                    entry.status = "已保存语言选择；下次启动生效；缺失译文使用中文回退".into();
                }
            }
        }
        value["entries"] = entries_value(&entries);
        self.write(&value)
            .map_err(|error| at_context("语言选择保存已尝试，但导入状态未能保存".into(), error))?;
        let (appearance_applied, appearance_error) = apply_group(
            &mut value,
            &mut entries,
            "appearance_baseline",
            &appearance_keys,
            prior.is_some(),
            policy,
            &json!(appearance),
            json!(appearance_candidate),
            || appearance_store.save(&appearance_candidate),
        );
        if appearance_applied {
            mark_partial_appearance_colors(&mut entries, &appearance_keys);
        }
        mark_protected_appearance_units(&mut entries, &appearance_protected);
        value["entries"] = entries_value(&entries);
        self.write(&value).map_err(|error| {
            at_context(
                l10n::text(
                    "ui.taskbar_appearance_save_attempted_but_import_status_could_not_be_saved",
                )
                .into(),
                error,
            )
        })?;
        let shortcuts = ShortcutStore::new(&self.root);
        let mut shortcut_error = None;
        for host in Host::ALL {
            let current = shortcuts.load(host)?;
            let (candidate, keys) = shortcut_candidate(import, host, &current, &mut entries);
            if keys.is_empty() {
                continue;
            }
            value[host.baseline()] = prior
                .as_ref()
                .and_then(|value| value.get(host.baseline()))
                .cloned()
                .unwrap_or_else(|| {
                    if shortcuts.path(host).exists() {
                        Value::Null
                    } else {
                        json!(current)
                    }
                });
            if shortcuts.has_native_choice(host)? && policy == ReimportPolicy::PreserveChanges {
                value[host.baseline()] = Value::Null;
            }
            let (_, error) = apply_group(
                &mut value,
                &mut entries,
                host.baseline(),
                &keys,
                prior.is_some() || shortcuts.path(host).try_exists()?,
                policy,
                &json!(current),
                json!(candidate),
                || shortcuts.save_imported(host, &candidate),
            );
            shortcut_error = shortcut_error.or(error);
            self.write(&value).map_err(|error| {
                at_context("双击动作保存已尝试，但导入状态未能保存".into(), error)
            })?;
        }
        value["entries"] = entries_value(&entries);
        self.write(&value)?;
        let tray_applied = self.promote_retained_tray()?;
        if let Some(retained) = self.retained()? {
            entries = retained.entries;
        }
        let has_failures = ranking_failed
            || entries
                .iter()
                .any(|entry| entry.status.starts_with("失败："));
        Ok(SettingsImportResult {
            appearance_applied,
            ranking_options_applied,
            skins_applied,
            floating_applied,
            tray_applied,
            summary: l10n::format(
                "ui.three_lines",
                &[
                    l10n::text(match (prior.is_some(), has_failures) {
                        (false, false) => "ui.import_completed",
                        (false, true) => "ui.import_completed_some_items_failed",
                        (true, false) => "ui.reimport_completed",
                        (true, true) => "ui.reimport_completed_some_items_failed",
                    }),
                    &import.summary(),
                    &entries
                        .iter()
                        .map(|e| {
                            format!(
                                "[{}] {} = {} — {}",
                                e.section,
                                e.key,
                                e.value,
                                status_text(&e.status)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\r\n"),
                ],
            ),
            display: (!preserve && !mapped.is_empty()).then_some(candidate),
            notifications_applied,
            updates_applied,
            login_applied,
            windows_error: notification_error
                .or(update_error)
                .or(login_error)
                .or(floating_error)
                .or(ranking_error)
                .or(skin_error)
                .or(language_error)
                .or(appearance_error)
                .or(shortcut_error),
            has_failures,
        })
    }
    /// Applies an already confirmed retained host language before the next UI session starts.
    /// A newer native choice, including an explicit system choice, always wins.
    /// # Errors
    /// Reports invalid retained metadata or durable-write failures; never reopens the old source.
    pub fn promote_retained_language(&self) -> io::Result<bool> {
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        if receipt.get("language_baseline").is_some() {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let Some(raw) = import.get("general", "language") else {
            return Ok(false);
        };
        let candidate = LanguageSettings::from_legacy(raw)?;
        let store = LanguageStore::new(&self.root);
        let has_native = store.path().try_exists()?;
        if !has_native {
            store.save(&candidate)?;
        }
        for entry in &mut import.entries {
            if entry.effective() && entry.section == "general" && entry.key == "language" {
                entry.status = if has_native {
                    "未生效：保留新版语言选择；可勾选覆盖后再次导入"
                } else {
                    "已保存语言选择；下次启动生效；缺失译文使用中文回退"
                }
                .into();
            }
        }
        receipt["language_baseline"] = if has_native {
            Value::Null
        } else {
            json!(candidate)
        };
        receipt["entries"] = entries_value(&import.entries);
        if let Err(error) = self.write(&receipt) {
            if !has_native {
                fs::remove_file(store.path()).map_err(|rollback| {
                    io::Error::other(format!(
                        "语言导入状态保存失败：{error}；恢复原值失败：{rollback}"
                    ))
                })?;
            }
            return Err(at_context(
                "语言导入状态保存失败；原语言选择已保留".into(),
                error,
            ));
        }
        Ok(!has_native)
    }

    /// Promotes an older retained `auto_run` value when no native login choice exists.
    /// This ordinary-startup path only saves the desired choice, never a Run registration.
    /// # Errors
    /// Reports unreadable receipts/settings or failed durable writes; preserves original source.
    pub fn promote_retained_login(&self) -> io::Result<bool> {
        let Some(mut value) = self.document()? else {
            return Ok(false);
        };
        if value.get("login_baseline").is_some() {
            return Ok(false);
        }
        let Some(mut import) = self.retained()? else {
            return Ok(false);
        };
        let Some(enabled) = import.get("general", "auto_run").and_then(parse_bool) else {
            return Ok(false);
        };
        let native_exists = self.root.join("login-settings.json").exists();
        let mut settings = LoginSettings::load(&self.root)?;
        let status = if native_exists {
            "未生效：保留新版登录选择；可勾选覆盖后再次导入"
        } else {
            settings.login_startup_enabled = enabled;
            settings.save(&self.root)?;
            "已保存选择：登录启动注册待在登录设置中明确应用；尚未写入 Run 项"
        };
        for entry in &mut import.entries {
            if entry.effective() && entry.section == "general" && entry.key == "auto_run" {
                entry.status = status.into();
            }
        }
        value["login_baseline"] = json!(if native_exists {
            enabled
        } else {
            settings.login_startup_enabled
        });
        value["entries"] = entries_value(&import.entries);
        self.write(&value)?;
        Ok(!native_exists)
    }
    fn write(&self, value: &Value) -> io::Result<()> {
        let temporary = self
            .root
            .join(format!("host-settings-import.{}.tmp", std::process::id()));
        let mut created = false;
        let mut write = || -> io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(value)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, self.path())
        };
        write().map_err(|e| {
            if created {
                let _ = fs::remove_file(&temporary);
            }
            at_context(format!("无法保存 {}", self.path().display()), e)
        })
    }
}

/// Fixed Lite `IniHelper::_GetString` searches the first matching section for
/// newline+key+' ' before trying newline+key+'=', regardless of their line order.
fn legacy_key_line(text: &str, section: &str, key: &str) -> Option<usize> {
    let marker = format!("[{section}]");
    let start = text.find(&marker)?;
    let after_header = start + marker.len();
    let end = text[after_header..]
        .find("\n[")
        .map_or(text.len(), |offset| after_header + offset + 1);
    for separator in [' ', '='] {
        if let Some(offset) = text[start..].find(&format!("\n{key}{separator}")) {
            let newline = start + offset;
            if newline < end {
                return Some(newline + 1);
            }
        }
    }
    None
}

#[derive(Debug)]
struct ImportFileError {
    context: String,
    source: io::Error,
}
impl std::fmt::Display for ImportFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}：{}", self.context, self.source)
    }
}
impl std::error::Error for ImportFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}
fn at_context(context: String, source: io::Error) -> io::Error {
    io::Error::new(source.kind(), ImportFileError { context, source })
}

/// Recovers the OS reason through the source/destination context used by this importer.
#[must_use]
pub fn windows_error(error: &io::Error) -> Option<i32> {
    error.raw_os_error().or_else(|| {
        let inner = error.get_ref()?;
        if let Some(context) = inner.downcast_ref::<ImportFileError>() {
            windows_error(&context.source)
        } else if let Some(settings) =
            inner.downcast_ref::<crate::display_settings::SettingsError>()
        {
            settings.windows_error
        } else {
            crate::history::windows_error(error)
        }
    })
}

fn protect_inherited_appearance_units(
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
fn mark_protected_appearance_units(entries: &mut [ImportedPreference], keys: &[(String, String)]) {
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
fn mark_partial_appearance_colors(entries: &mut [ImportedPreference], keys: &[(&str, &str)]) {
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

fn partial_display_entry(entry: &ImportedPreference) -> bool {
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

fn baseline_matches(key: &str, baseline: Option<&Value>, current: &Value) -> bool {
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

#[allow(
    clippy::too_many_arguments,
    reason = "one import group and its explicit persistence boundary"
)]
fn apply_group(
    value: &mut Value,
    entries: &mut [ImportedPreference],
    baseline_key: &str,
    keys: &[(&str, &str)],
    repeated: bool,
    policy: ReimportPolicy,
    current: &Value,
    candidate: Value,
    save: impl FnOnce() -> io::Result<()>,
) -> (bool, Option<i32>) {
    if keys.is_empty() {
        return (false, None);
    }
    let preserve = repeated
        && policy == ReimportPolicy::PreserveChanges
        && !baseline_matches(baseline_key, value.get(baseline_key), current);
    let (status, applied, error_code) = if preserve {
        (
            "未生效：保留新版修改；可勾选覆盖后再次导入".into(),
            false,
            None,
        )
    } else {
        match save() {
            Ok(()) => {
                value[baseline_key] = candidate;
                ("已应用并保存".into(), true, None)
            }
            Err(error) => (
                format!("失败：{error}；原值已保留"),
                false,
                windows_error(&error),
            ),
        }
    };
    for entry in entries.iter_mut() {
        if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
            entry.status.clone_from(&status);
        }
    }
    value["entries"] = entries_value(entries);
    (applied, error_code)
}

fn notification_value(value: &NotificationSettings) -> Value {
    json!([
        value.traffic_tip_enable,
        value.traffic_tip_value,
        u8::from(value.traffic_tip_unit == TrafficUnit::Gb),
        value.memory_usage_tip_enable,
        value.memory_tip_value
    ])
}

fn floating_value(value: &FloatingSettings) -> Value {
    // DPI is environmental metadata rather than a user preference for reimport protection.
    json!({"visible":value.visible,"always_on_top":value.always_on_top,"locked":value.locked,
        "click_through":value.click_through,"hide_fullscreen":value.hide_fullscreen,
        "taskbar_visible":value.taskbar_visible,"position":value.position})
}

fn floating_description(value: &FloatingSettings) -> String {
    l10n::format(
        "ui.visible_topmost_locked_click_through_hide_fullscreen_taskbar_position",
        &[
            &value.visible.to_string(),
            &value.always_on_top.to_string(),
            &value.locked.to_string(),
            &value.click_through.to_string(),
            &value.hide_fullscreen.to_string(),
            &value.taskbar_visible.to_string(),
            &format!("{:?}", value.position),
        ],
    )
}

fn display_description(value: &DisplaySettings) -> String {
    use crate::taskbar_target::TaskbarTargetPreference as Target;
    let description = l10n::format(
        "ui.ms_gpu_disk",
        &[
            &value
                .items()
                .iter()
                .map(|item| item.label())
                .collect::<Vec<_>>()
                .join("、"),
            value.network_unit().label(),
            value.memory_unit().label(),
            &value.refresh_ms().to_string(),
            value
                .gpu_device()
                .unwrap_or_else(|| l10n::text("ui.automatic_all_hardware_gpus")),
            value.disk_device().unwrap_or("_Total"),
        ],
    );
    let target = match value.taskbar_target() {
        None | Some(Target::Primary) => l10n::text("ui.primary_display").into(),
        Some(Target::Device(_)) => l10n::text("ui.saved_display").into(),
        Some(Target::LegacySecondary(index)) => {
            format!(
                "{} {}",
                l10n::text("ui.secondary_display"),
                u64::from(*index) + 1
            )
        }
        Some(Target::LegacyUnavailable(_)) => {
            l10n::text("ui.selected_display_unavailable_using_primary_selection_retained").into()
        }
    };
    format!("{description}；{}：{target}", l10n::text("ui.display"))
}
fn notification_description(value: &NotificationSettings) -> String {
    l10n::format(
        "ui.traffic_alert_memory_alert",
        &[
            &value.traffic_tip_enable.to_string(),
            &value.traffic_tip_value.to_string(),
            value.traffic_tip_unit.label(),
            &value.memory_usage_tip_enable.to_string(),
            &value.memory_tip_value.to_string(),
        ],
    )
}

fn shortcut_candidate<'a>(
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

fn entries_value(entries: &[ImportedPreference]) -> Value {
    json!(
        entries
            .iter()
            .map(|e| json!({"section":e.section,"key":e.key,"value":e.value,"status":e.status}))
            .collect::<Vec<_>>()
    )
}

fn display_value(settings: &DisplaySettings) -> Value {
    let mut value = json!({"items":settings.items().iter().map(|item| item.key()).collect::<Vec<_>>(), "network":match settings.network_unit() { NetworkUnit::AutomaticBytes => "auto_bytes", NetworkUnit::AutomaticBits => "auto_bits", NetworkUnit::Kibibytes => "kibibytes", NetworkUnit::Mibibytes => "mibibytes" }, "memory":match settings.memory_unit() { MemoryUnit::Percent => "percent",MemoryUnit::Mebibytes => "mebibytes",MemoryUnit::Gibibytes => "gibibytes" }, "refresh_ms":settings.refresh_ms()});
    // Keep old receipts comparable until an explicit nondefault CPU method is selected.
    if settings.cpu_usage_method() != crate::monitor::CpuUsageMethod::default() {
        value["cpu_usage_method"] = json!(settings.cpu_usage_method());
    }
    // Omit the default automatic choice so receipts from before GPU selection
    // remain comparable; an explicit later choice still protects the whole group.
    if let Some(device) = settings.gpu_device() {
        value["gpu_device"] = json!(device);
    }
    // Default Total is omitted for receipts written before disk selection existed.
    if let Some(device) = settings.disk_device() {
        value["disk_device"] = json!(device);
    }
    if let Some(target) = settings.taskbar_target() {
        value["taskbar_target"] = json!(target);
    }
    value
}

fn legacy_item(item: MonitorItem) -> Option<(u32, usize)> {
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
fn supported_mask() -> u32 {
    MonitorItem::ALL
        .into_iter()
        .filter_map(legacy_item)
        .fold(0, |mask, (bit, _)| mask | (1 << bit))
}

#[allow(
    clippy::too_many_lines,
    reason = "keep legacy value validation and retained-status wording in one table"
)]
fn pending_status(section: &str, key: &str, value: &str) -> &'static str {
    if section.starts_with("skin_") {
        match key {
            "font_name" if value.is_empty() || value.contains('\0') => {
                return "失败：皮肤字体名称无效；原值已保留";
            }
            "font_size" if !value.parse::<i32>().is_ok_and(|v| (1..=200).contains(&v)) => {
                return "失败：皮肤字号须为 1–200；原值已保留";
            }
            "font_style" if !value.parse::<u8>().is_ok_and(|v| v <= 15) => {
                return "失败：皮肤字体样式须为 0–15；原值已保留";
            }
            "text_color"
                if value
                    .split(',')
                    .filter(|v| !v.trim().is_empty())
                    .any(|v| !v.trim().parse::<u32>().is_ok_and(|v| v <= 0x00ff_ffff)) =>
            {
                return "失败：皮肤颜色须为 COLORREF 整数；原值已保留";
            }
            "specify_each_item_color" if parse_bool(value).is_none() => {
                return "失败：皮肤颜色开关须为布尔值；原值已保留";
            }
            _ => {}
        }
    }
    let reason = match (section, key) {
        ("general", "language") if LanguageSettings::from_legacy(value).is_err() => {
            Some("失败：原版语言标记格式无效；原值已保留")
        }
        ("general", "hard_disk_name") if value != "_Total" => Some(
            "未生效：原版磁盘名称只含可复用的设备序号，不能证明硬件身份；请在磁盘设置重新选择，原值保留",
        ),
        ("general", "monitor_time_span")
            if !value
                .parse::<u32>()
                .is_ok_and(|v| (250..=3000).contains(&v)) =>
        {
            Some("失败：刷新间隔须为 250–3000 毫秒；保留当前设置与原值")
        }
        ("general", "check_update_when_start" | "auto_run")
        | ("task_bar" | "config", "show_tool_tip")
        | ("task_bar", "unit_byte" | "show_taskbar_wnd_in_secondary_display")
        | ("notify_tip", "traffic_tip_enable" | "memory_usage_tip_enable")
        | (
            "config",
            "always_on_top"
            | "lock_window_pos"
            | "mouse_penetrate"
            | "show_task_bar_wnd"
            | "hide_main_wnd_when_fullscreen"
            | "hide_main_window"
            | "alow_out_of_border"
            | "show_cpu_memory",
        ) if parse_bool(value).is_none() => {
            Some("失败：须为 true、false 或整数；保留当前设置与原值")
        }
        ("config", "position_x" | "position_y") if value.parse::<i32>().is_err() => {
            Some("失败：悬浮窗坐标须为 32 位整数；保留当前位置与原值")
        }
        ("config", "transparency")
            if !value
                .parse::<u8>()
                .is_ok_and(|v| crate::floating::OPACITY_CHOICES.contains(&v)) =>
        {
            Some("未生效：不透明度仅支持 100、80、60、40%；原值已保留")
        }
        ("task_bar", "tbar_display_item") if value.parse::<u32>().is_err() => {
            Some("失败：监控项掩码须为非负整数；保留当前设置与原值")
        }
        ("task_bar", "secondary_display_index") if value.parse::<u32>().is_err() => {
            Some("失败：副显示器序号须为非负整数；原值已保留")
        }
        ("task_bar", "item_order")
            if value
                .split(',')
                .filter(|v| !v.trim().is_empty())
                .any(|v| v.trim().parse::<usize>().is_err()) =>
        {
            Some("失败：监控项顺序须为逗号分隔的非负整数；保留当前设置与原值")
        }
        ("task_bar", "task_bar_speed_unit" | "memory_display")
            if !matches!(value, "0" | "1" | "2") =>
        {
            Some("失败：原版单位枚举值须为 0、1 或 2；保留当前设置与原值")
        }
        ("notify_tip", "traffic_tip_unit") if !matches!(value, "0" | "1") => {
            Some("失败：流量提醒单位须为 0 (MB) 或 1 (GB)；保留当前设置与原值")
        }
        ("notify_tip", "traffic_tip_value")
            if !value.parse::<u16>().is_ok_and(|v| (1..=32767).contains(&v)) =>
        {
            Some("失败：流量提醒阈值须为 1–32767；保留当前设置与原值")
        }
        ("notify_tip", "memory_tip_value")
            if !value.parse::<u8>().is_ok_and(|v| (1..=100).contains(&v)) =>
        {
            Some("失败：内存提醒阈值须为 1–100%；保留当前设置与原值")
        }
        _ => None,
    };
    reason.unwrap_or("未生效：此值或格式尚未映射；原值已保留")
}
