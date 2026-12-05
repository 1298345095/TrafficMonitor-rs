//! Retained desktop preferences and their native-choice protection.
use super::super::{HostSettingsStore, errors::at_context, receipt::entries_value};
use super::super::{
    candidates::{parse_bool, shortcut_candidate},
    receipt::ranking_options_value,
};
use crate::{
    host_shortcuts::{Host, ShortcutStore},
    localization::{LanguageSettings, LanguageStore},
    login::LoginSettings,
    process_ranking::ProcessRankingSettings,
    tray::{TraySettings, TrayStore},
};
use serde_json::{Value, json};
use std::{fs, io};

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
                crate::persistence::replace_synced(&path, &bytes)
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

    pub(in crate::host_settings) fn has_ranking_area_choice(&self) -> io::Result<bool> {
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
        let native_path = self.root.join("login-settings.json");
        let native_exists = native_path.try_exists()?;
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
        if let Err(error) = self.write(&value) {
            if !native_exists && let Err(rollback) = fs::remove_file(&native_path) {
                return Err(at_context(
                    format!("登录选择导入状态未保存，且无法移除新建设置：{rollback}"),
                    error,
                ));
            }
            return Err(error);
        }
        Ok(!native_exists)
    }
}
