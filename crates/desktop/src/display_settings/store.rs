//! Versioned display settings persistence; formatting never reads these files.
use super::{DisplaySettings, MemoryUnit, MonitorItem, NativeTaskbarPosition, NetworkUnit};
use crate::{localization::text, monitor::CpuUsageMethod, user_data::UserData};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub struct LoadedSettings {
    pub settings: DisplaySettings,
    pub used_defaults: bool,
}

#[derive(Debug)]
pub struct SettingsError {
    pub windows_error: Option<i32>,
    message: String,
}
impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(formatter)
    }
}
impl std::error::Error for SettingsError {}

pub struct SettingsStore {
    path: PathBuf,
}
impl SettingsStore {
    #[must_use]
    pub fn new(data: &UserData) -> Self {
        Self {
            path: data.root().join("display-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Reports the full configuration path and the read, version or validation error.
    pub fn load(&self) -> Result<LoadedSettings, SettingsError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadedSettings {
                    settings: DisplaySettings::default(),
                    used_defaults: true,
                });
            }
            Err(error) => return Err(self.io_error("读取", &error)),
        };
        Self::decode(&bytes)
            .map(|settings| LoadedSettings {
                settings,
                used_defaults: false,
            })
            .map_err(|error| SettingsError {
                windows_error: None,
                message: format!("{}：{error}", self.path.display()),
            })
    }
    fn decode(bytes: &[u8]) -> Result<DisplaySettings, String> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if value["version"].as_u64() != Some(1) {
            return Err(text("ui.unsupported_display_settings_version").into());
        }
        let items = value["items"]
            .as_array()
            .ok_or(text("ui.the_monitoring_item_list_is_missing"))?
            .iter()
            .map(|value| {
                MonitorItem::ALL
                    .into_iter()
                    .find(|item| Some(item.key()) == value.as_str())
                    .ok_or_else(|| text("ui.unrecognized_monitoring_item").to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let network = NetworkUnit::ALL
            .into_iter()
            .find(|unit| Some(unit.key()) == value["network_unit"].as_str())
            .ok_or(text("ui.unrecognized_network_speed_unit"))?;
        let memory = MemoryUnit::ALL
            .into_iter()
            .find(|unit| Some(unit.key()) == value["memory_unit"].as_str())
            .ok_or(text("ui.unrecognized_memory_unit"))?;
        let refresh = value["refresh_ms"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(text("ui.the_refresh_interval_must_be_an_integer"))?;
        let gpu_device = match &value["gpu_device"] {
            Value::Null => None,
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            _ => return Err(text("ui.unrecognized_gpu_device_selection").into()),
        };
        let disk_device = match &value["disk_device"] {
            Value::Null => None,
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            _ => return Err(text("ui.unrecognized_disk_device_selection").into()),
        };
        let target: Option<crate::taskbar_target::TaskbarTargetPreference> =
            serde_json::from_value(value["taskbar_target"].clone()).map_err(|e| e.to_string())?;
        let cpu_usage_method = value.get("cpu_usage_method").map_or_else(
            || Ok(CpuUsageMethod::default()),
            |value| {
                serde_json::from_value(value.clone())
                    .map_err(|_| text("ui.unrecognized_cpu_usage_method").to_owned())
            },
        )?;
        if let Some(target) = &target {
            target.validate()?;
        }
        let position = value.get("native_taskbar_position").map_or_else(
            || Ok(NativeTaskbarPosition::default()),
            |value| serde_json::from_value(value.clone()).map_err(|e| e.to_string()),
        )?;
        DisplaySettings::new(items, network, memory, refresh).map(|s| {
            s.with_cpu_usage_method(cpu_usage_method)
                .with_gpu_device(gpu_device)
                .with_disk_device(disk_device)
                .with_taskbar_target(target)
                .with_native_taskbar_position(position)
        })
    }
    /// Replaces only this feature's file after the complete new document has been written.
    /// # Errors
    /// Reports the destination path and OS reason. Failed writes do not report success.
    pub fn save(&self, settings: &DisplaySettings) -> Result<(), SettingsError> {
        if let Some(target) = settings.taskbar_target() {
            target.validate().map_err(|message| SettingsError {
                windows_error: None,
                message,
            })?;
        }
        let value = json!({
            "version": 1,
            "items": settings.items().iter().map(|i| i.key()).collect::<Vec<_>>(),
            "network_unit": settings.network_unit().key(),
            "memory_unit": settings.memory_unit().key(),
            "refresh_ms": settings.refresh_ms(),
            "cpu_usage_method": settings.cpu_usage_method(),
            "gpu_device": settings.gpu_device(),
            "disk_device": settings.disk_device(),
            "taskbar_target": settings.taskbar_target(),
            "native_taskbar_position": settings.native_taskbar_position(),
        });
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut temporary_created = false;
        let result = (|| -> io::Result<()> {
            let bytes = serde_json::to_vec_pretty(&value)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            temporary_created = true;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            if temporary_created {
                let _ = fs::remove_file(&temporary);
            }
            return Err(self.io_error("保存", &error));
        }
        Ok(())
    }
    fn io_error(&self, operation: &str, error: &io::Error) -> SettingsError {
        SettingsError {
            windows_error: error.raw_os_error(),
            message: format!("无法{operation} {}：{error}", self.path.display()),
        }
    }
}
