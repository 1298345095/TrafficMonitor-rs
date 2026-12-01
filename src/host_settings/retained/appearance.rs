//! Retained appearance preferences and their native-choice protection.
use super::super::{
    HostSettingsStore, ReimportPolicy,
    candidates::appearance_candidate,
    errors::at_context,
    policy::{
        baseline_matches, mark_partial_appearance_colors, mark_protected_appearance_units,
        protect_inherited_appearance_units,
    },
    receipt::entries_value,
};
use crate::{
    display_settings::{MonitorItem, SettingsStore},
    localization as l10n,
    taskbar_appearance::{Appearance, AppearanceStore},
    user_data::UserData,
};
use serde_json::json;
use std::{fs, io};

impl HostSettingsStore {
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
}
