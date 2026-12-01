//! Retained display preferences and their native-choice protection.
use super::super::{HostSettingsStore, errors::at_context, receipt::entries_value};
use super::super::{policy::partial_display_entry, receipt::display_value};
use crate::{
    display_settings::{MonitorItem, SettingsStore},
    localization as l10n,
    user_data::UserData,
};
use std::{fs, io};

impl HostSettingsStore {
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
}
