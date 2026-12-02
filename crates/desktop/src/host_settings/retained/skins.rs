//! Retained skins preferences and their native-choice protection.
use super::super::candidates::skin_candidate;
use super::super::{HostSettingsStore, receipt::entries_value};
use crate::skins::{SkinSettings, SkinSettingsStore};
use serde_json::json;
use std::{fs, io};

impl HostSettingsStore {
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
            if entry.effective()
                && entry.section == "skins"
                && let Some((_, error)) = results.iter().find(|(key, _)| *key == entry.key)
            {
                entry.status = error.as_ref().map_or_else(
                    || {
                        "已保存主题皮肤选择；资源由浮窗载入，缺失或无效时保留原外观，可修改目录修复"
                            .into()
                    },
                    |error| format!("未生效：{error}；原名称已保留，可在皮肤设置修复"),
                );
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
}
