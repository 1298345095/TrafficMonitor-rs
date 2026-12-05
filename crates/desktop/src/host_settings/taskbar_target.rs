//! Promote only a confirmed snapshot and bind its old ordinal once, without legacy file I/O.
use super::{
    HostSettingsImport, HostSettingsStore,
    candidates::parse_bool,
    receipt::{display_value, entries_value, entry_effective},
};
use crate::{
    display_settings::{DisplaySettings, SettingsStore},
    taskbar_target::{TaskbarTarget, TaskbarTargetPreference as Choice},
    user_data::UserData,
};
use std::{fs, io};

impl HostSettingsImport {
    pub(super) fn taskbar_target_candidate(
        &self,
        current: Option<&Choice>,
    ) -> (Option<Choice>, Vec<(&'static str, &'static str)>) {
        let Some(enabled) = self
            .get("task_bar", "show_taskbar_wnd_in_secondary_display")
            .and_then(parse_bool)
        else {
            return (current.cloned(), Vec::new());
        };
        let mut keys = vec![("task_bar", "show_taskbar_wnd_in_secondary_display")];
        if !enabled {
            return (Some(Choice::Primary), keys);
        }
        let index = match self.get("task_bar", "secondary_display_index") {
            None => 0,
            Some(value) => match value.parse::<u32>() {
                Ok(index) => {
                    keys.push(("task_bar", "secondary_display_index"));
                    index
                }
                Err(_) => return (current.cloned(), Vec::new()),
            },
        };
        (Some(Choice::LegacySecondary(index)), keys)
    }
}

impl HostSettingsStore {
    /// Activates the newly supported target from the user's confirmed retained import.
    /// An explicit native choice, including primary, always wins.
    /// # Errors
    /// Reports settings/receipt failure and restores the old settings on receipt failure.
    pub fn promote_retained_taskbar_target(&self) -> io::Result<bool> {
        let Some(import) = self.retained()? else {
            return Ok(false);
        };
        let Some(mut receipt) = self.document()? else {
            return Ok(false);
        };
        let data = UserData::open_at(&self.root)?;
        let store = SettingsStore::new(&data);
        let loaded = store.load().map_err(io::Error::other)?;
        if loaded.settings.taskbar_target().is_some() {
            return Ok(false);
        }
        let (target, keys) = import.taskbar_target_candidate(None);
        if keys.is_empty() {
            return Ok(false);
        }
        let candidate = loaded.settings.clone().with_taskbar_target(target);
        let mut entries = import.entries;
        for entry in &mut entries {
            if entry.effective() && keys.contains(&(entry.section.as_str(), entry.key.as_str())) {
                entry.status = "已应用并保存：任务栏目标选择（保留快照；旧序号待绑定）".into();
            }
        }
        if receipt.get("display_baseline") == Some(&display_value(&loaded.settings)) {
            receipt["display_baseline"] = display_value(&candidate);
        }
        receipt["entries"] = entries_value(&entries);
        store.save(&candidate).map_err(io::Error::other)?;
        if let Err(error) = self.write(&receipt) {
            let rollback = if loaded.used_defaults {
                fs::remove_file(store.path())
            } else {
                store.save(&loaded.settings).map_err(io::Error::other)
            };
            rollback.map_err(|rollback| {
                io::Error::other(format!(
                    "target import receipt failed: {error}; rollback failed: {rollback}"
                ))
            })?;
            return Err(error);
        }
        Ok(true)
    }

    /// Bind an imported ordinal against the current candidates exactly once, keeping primary
    /// fallback when the ordinal is absent. This never reads the original configuration.
    /// # Errors
    /// Reports native/receipt failures; a receipt failure rolls back the binding for retry.
    pub fn bind_taskbar_target(
        &self,
        targets: &[TaskbarTarget],
    ) -> io::Result<Option<DisplaySettings>> {
        let data = UserData::open_at(&self.root)?;
        let store = SettingsStore::new(&data);
        let loaded = store.load().map_err(io::Error::other)?;
        let Some(target @ Choice::LegacySecondary(_)) = loaded.settings.taskbar_target() else {
            return Ok(None);
        };
        let target = target.bind_legacy(targets);
        let candidate = loaded
            .settings
            .clone()
            .with_taskbar_target(Some(target.clone()));
        let receipt = self.document()?.map(|mut receipt| {
            if receipt.get("display_baseline") == Some(&display_value(&loaded.settings)) {
                receipt["display_baseline"] = display_value(&candidate);
            }
            if let Some(entries) = receipt["entries"].as_array_mut() {
                for entry in entries {
                    if entry_effective(entry) == Some(true)
                        && entry["section"] == "task_bar"
                        && matches!(
                            entry["key"].as_str(),
                            Some(
                                "show_taskbar_wnd_in_secondary_display" | "secondary_display_index"
                            )
                        )
                        && entry["status"]
                            .as_str()
                            .is_some_and(|status| status.starts_with("已应用"))
                    {
                        entry["status"] =
                            serde_json::json!(if matches!(target, Choice::Device(_)) {
                                "已应用并保存：旧副屏序号已绑定显示器身份"
                            } else {
                                "已保存：旧副屏序号不可用；暂用主显示器，需重新选择"
                            });
                    }
                }
            }
            receipt
        });
        store.save(&candidate).map_err(io::Error::other)?;
        if let Some(receipt) = receipt
            && let Err(error) = self.write(&receipt)
        {
            store.save(&loaded.settings).map_err(|rollback| {
                io::Error::other(format!(
                    "target binding receipt failed: {error}; rollback failed: {rollback}"
                ))
            })?;
            return Err(error);
        }
        Ok(Some(candidate))
    }
}
