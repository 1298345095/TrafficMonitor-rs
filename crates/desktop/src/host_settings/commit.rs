//! Explicit confirmed-import transaction. Retain bytes before applying feature-owned saves.
//! Each group publishes its durable outcome in order, preserving existing retry semantics.
use super::{
    HostSettingsImport, HostSettingsStore, ImportedPreference, ReimportPolicy,
    SettingsImportResult,
    candidates::{appearance_candidate, parse_bool, shortcut_candidate, skin_candidate},
    errors::at_context,
    policy::{
        baseline_matches, mark_partial_appearance_colors, mark_protected_appearance_units,
        partial_display_entry, protect_inherited_appearance_units,
    },
    receipt::{
        display_value, entries_value, floating_value, notification_value, ranking_options_value,
    },
    report::completion_summary,
    windows_error,
};
use crate::{
    display_settings::SettingsStore,
    floating::FloatingSettingsStore,
    host_shortcuts::{Host, ShortcutStore},
    localization::{self as l10n, LanguageSettings, LanguageStore},
    login::{LoginSettings, LoginStartup},
    notifications::NotificationSettings,
    process_ranking::ProcessRankingSettings,
    skins::SkinSettingsStore,
    taskbar_appearance::AppearanceStore,
    updates::UpdateSettings,
    user_data::UserData,
};
use serde_json::{Value, json};
use std::{io, path::Path};

impl HostSettingsStore {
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
                if entry.effective()
                    && mapped.contains(&(entry.section.as_str(), entry.key.as_str()))
                {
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
            .any(|entry| entry.effective() && entry.status.starts_with("失败："));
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
                .any(|entry| entry.effective() && entry.status.starts_with("失败："));
        Ok(SettingsImportResult {
            appearance_applied,
            ranking_options_applied,
            skins_applied,
            floating_applied,
            tray_applied,
            summary: completion_summary(import, &entries, prior.is_some(), has_failures),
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
