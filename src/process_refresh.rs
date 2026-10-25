//! Process data cadence, independently owned by the current desktop user.
use serde::{Deserialize, Serialize};
use std::{fs, io, io::Write, path::Path};

pub const CHOICES: [u32; 4] = [100, 250, 500, 1000];
pub const FILE: &str = "process-refresh.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefreshOrigin {
    #[default]
    Default,
    Native,
    Imported,
    Existing,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessRefreshSettings {
    pub version: u32,
    pub refresh_ms: u32,
    pub origin: RefreshOrigin,
}
impl Default for ProcessRefreshSettings {
    fn default() -> Self {
        Self {
            version: 1,
            refresh_ms: 500,
            origin: RefreshOrigin::Default,
        }
    }
}
impl ProcessRefreshSettings {
    /// # Errors
    /// Reports invalid/unreadable saved data. Only an absent choice uses the 500 ms default.
    pub fn load(root: &Path) -> io::Result<Self> {
        match fs::read(root.join(FILE)) {
            Ok(bytes) => {
                let settings: Self = serde_json::from_slice(&bytes)?;
                settings.validate()?;
                Ok(settings)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::previous_choice(root),
            Err(error) => Err(error),
        }
    }
    fn previous_choice(root: &Path) -> io::Result<Self> {
        // Ticket 20 wrote refresh_ms to the repaint file. Migrate only a proven imported
        // value or a non-default existing value; another view saving default 250 is not a choice.
        let receipt: serde_json::Value = match fs::read(root.join("process-import-settings.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => serde_json::Value::Null,
            Err(error) => return Err(error),
        };
        if receipt["refresh_data_file"].as_str() == Some(FILE) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "process data refresh file missing; retained import/repaint value is not applied",
            ));
        }
        let details: serde_json::Value = match fs::read(root.join("process-details.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let Some(value) = details
            .get("refresh_ms")
            .and_then(serde_json::Value::as_u64)
        else {
            return Ok(Self::default());
        };
        let imported = receipt["values"]["refresh_ms"].as_u64() == Some(value)
            && receipt["baselines"]["process-details.json"]["refresh_ms"].as_u64() == Some(value);
        if value == 250 && !imported {
            return Ok(Self::default());
        }
        let settings = Self {
            version: 1,
            refresh_ms: u32::try_from(value).map_err(io::Error::other)?,
            origin: if imported {
                RefreshOrigin::Imported
            } else {
                RefreshOrigin::Existing
            },
        };
        settings.validate()?;
        Ok(settings)
    }
    /// # Errors
    /// Rejects malformed versions, origins, periods and native values outside the four choices.
    pub fn validate(&self) -> io::Result<()> {
        if self.version != 1
            || !(100..=2000).contains(&self.refresh_ms)
            || (self.origin == RefreshOrigin::Native && !CHOICES.contains(&self.refresh_ms))
            || (self.origin == RefreshOrigin::Default && self.refresh_ms != 500)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid process data refresh settings",
            ));
        }
        Ok(())
    }
    /// Saves explicit intent even when the chosen value equals the current default/import.
    /// # Errors
    /// Rejects non-UI values or reports the actual atomic-save failure.
    pub fn save_native(root: &Path, refresh_ms: u32) -> io::Result<Self> {
        let settings = Self {
            version: 1,
            refresh_ms,
            origin: RefreshOrigin::Native,
        };
        settings.validate()?;
        let path = root.join(FILE);
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(&settings)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() && created {
            let _ = fs::remove_file(temporary);
        }
        result?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_data_save_never_promotes_a_saved_repaint_interval_and_import_can_retry() {
        let root = std::env::temp_dir().join(format!(
            "tm-refresh-import-save-failure-{}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("settings.json");
        fs::write(&source, br#"{"refresh_ms":750}"#).unwrap();
        let blocked_temporary = root
            .join(FILE)
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir(&blocked_temporary).unwrap();
        let imported = crate::process_import::ProcessSettingsImport::read(&source).unwrap();
        let report = imported
            .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
            .unwrap();
        assert!(
            report.contains("未应用") && report.contains(FILE),
            "{report}"
        );
        assert_eq!(
            crate::process_details::ProcessDetailsSettings::load(&root)
                .unwrap()
                .refresh_ms,
            750
        );
        assert!(
            ProcessRefreshSettings::load(&root).is_err(),
            "repaint success is never data success"
        );
        fs::remove_dir(blocked_temporary).unwrap();
        imported
            .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
            .unwrap();
        assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 750);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn imported_arbitrary_legacy_period_and_prior_receipt_are_exact_and_defaults_stay_distinct() {
        let root = std::env::temp_dir().join(format!("tm-refresh-legacy-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let details = crate::process_details::ProcessDetailsSettings {
            refresh_ms: 750,
            ..Default::default()
        };
        details.save(&root).unwrap();
        fs::write(
            root.join("process-import-settings.json"),
            serde_json::to_vec(&serde_json::json!({
                "values":{"refresh_ms":750},"baselines":{"process-details.json":details}
            }))
            .unwrap(),
        )
        .unwrap();
        let migrated = ProcessRefreshSettings::load(&root).unwrap();
        assert_eq!(migrated.origin, RefreshOrigin::Imported);
        assert_eq!(migrated.refresh_ms, 750);
        assert!(!CHOICES.contains(&migrated.refresh_ms));
        assert!(ProcessRefreshSettings::save_native(&root, 750).is_err());
        fs::write(root.join("settings.json"), br#"{"refresh_ms":2000}"#).unwrap();
        let import =
            crate::process_import::ProcessSettingsImport::read(&root.join("settings.json"))
                .unwrap();
        let report = import
            .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
            .unwrap();
        assert!(
            report.contains("数据完成区间") && report.contains("服务确认"),
            "{report}"
        );
        assert_eq!(
            ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
            2000
        );
        ProcessRefreshSettings::save_native(&root, 1000).unwrap();
        import
            .commit(&root, crate::process_import::SettingsPolicy::ReplaceNative)
            .unwrap();
        assert_eq!(
            ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
            1000
        );
        fs::write(
            root.join(FILE),
            br#"{"version":1,"refresh_ms":42,"origin":"Imported"}"#,
        )
        .unwrap();
        assert!(ProcessRefreshSettings::load(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn explicit_same_value_native_choice_survives_reopen_and_protects_import() {
        let root = std::env::temp_dir().join(format!("tm-refresh-settings-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        // Another native view saving its default repaint interval is not a data choice.
        crate::process_details::ProcessDetailsSettings::default()
            .save(&root)
            .unwrap();
        assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 500);
        ProcessRefreshSettings::save_native(&root, 500).unwrap();
        let reopened = ProcessRefreshSettings::load(&root).unwrap();
        assert_eq!(reopened.origin, RefreshOrigin::Native);
        let source = root.join("settings.json");
        fs::write(&source, br#"{"refresh_ms":100}"#).unwrap();
        let imported = crate::process_import::ProcessSettingsImport::read(&source).unwrap();
        let report = imported
            .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
            .unwrap();
        assert!(report.contains("保护"), "{report}");
        assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 500);
        assert_eq!(fs::read(&source).unwrap(), br#"{"refresh_ms":100}"#);
        fs::remove_dir_all(root).unwrap();
    }
}
