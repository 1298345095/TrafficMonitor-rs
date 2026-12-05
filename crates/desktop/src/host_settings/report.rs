//! Human-readable import preview and reports. Canonical receipt values stay language-independent.
use super::{
    HostSettingsImport, HostSettingsStore, ImportedPreference, ReimportPolicy,
    candidates::{appearance_candidate, parse_bool, shortcut_candidate, skin_candidate},
    errors::at_context,
    policy::{
        baseline_matches, mark_protected_appearance_units, protect_inherited_appearance_units,
    },
    receipt::{display_value, floating_value, notification_value, ranking_options_value},
};
use crate::{
    display_settings::{DisplaySettings, SettingsStore},
    floating::{FloatingSettings, FloatingSettingsStore},
    host_shortcuts::{Host, ShortcutStore},
    localization::{self as l10n, LanguageSettings, LanguageStore},
    login::LoginSettings,
    notifications::NotificationSettings,
    process_ranking::ProcessRankingSettings,
    skins::SkinSettingsStore,
    taskbar_appearance::{Appearance, AppearanceStore},
    updates::UpdateSettings,
    user_data::UserData,
};
use serde_json::json;
use std::io;

impl HostSettingsImport {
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
        format!("{}\r\n{}", self.summary(), entries_report(&self.entries))
    }
}

impl HostSettingsStore {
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
                    if entry.effective()
                        && keys.contains(&(entry.section.as_str(), entry.key.as_str()))
                    {
                        entry.status = "未生效：保留新版双击动作选择".into();
                    }
                }
            }
        }
        if policy == ReimportPolicy::ReplaceChanges {
            lines.push(l10n::text("ui.replacement_selected_replace_eligible_native_changes_explicit_floating_window_opacity_an").into());
        }
        mark_protected_appearance_units(&mut entries, &appearance_protected);
        lines.extend(entries.iter().map(entry_line));
        Ok(lines.join("\r\n"))
    }
}

pub(super) fn completion_summary(
    import: &HostSettingsImport,
    entries: &[ImportedPreference],
    repeated: bool,
    has_failures: bool,
) -> String {
    l10n::format(
        "ui.three_lines",
        &[
            l10n::text(match (repeated, has_failures) {
                (false, false) => "ui.import_completed",
                (false, true) => "ui.import_completed_some_items_failed",
                (true, false) => "ui.reimport_completed",
                (true, true) => "ui.reimport_completed_some_items_failed",
            }),
            &import.summary(),
            &entries_report(entries),
        ],
    )
}

fn entries_report(entries: &[ImportedPreference]) -> String {
    entries
        .iter()
        .map(entry_line)
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn entry_line(entry: &ImportedPreference) -> String {
    format!(
        "[{}] {} = {} — {}",
        entry.section,
        entry.key,
        entry.value,
        status_text(&entry.status)
    )
}

// Persist canonical statuses unchanged. Only this presentation boundary resolves builtin text;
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
        Some(Target::Selected { primary, devices }) => {
            let mut labels = devices.clone();
            if *primary {
                labels.insert(0, l10n::text("ui.primary_display").into());
            }
            labels.join("、")
        }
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
