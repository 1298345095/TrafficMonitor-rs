//! Retained floating preferences and their native-choice protection.
use super::super::{
    HostSettingsImport, ImportedPreference, candidates::parse_bool, receipt::floating_value,
};
use super::super::{HostSettingsStore, errors::at_context, receipt::entries_value};
use crate::floating::{FloatingSettings, FloatingSettingsStore};
use std::{fs, io};

impl HostSettingsStore {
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
    pub(in crate::host_settings) fn apply_floating_preferences(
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
}
