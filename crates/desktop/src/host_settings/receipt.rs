//! Durable import receipts and compatibility baselines. Receipt reads never reopen source files.
use super::{HostSettingsImport, HostSettingsStore, ImportedPreference, errors::at_context};
use crate::{
    display_settings::{DisplaySettings, MemoryUnit, NativeTaskbarPosition, NetworkUnit},
    floating::FloatingSettings,
    notifications::{NotificationSettings, TrafficUnit},
    process_ranking::ProcessRankingSettings,
};
use serde_json::{Value, json};
use std::{fs, io, path::PathBuf};

impl HostSettingsStore {
    pub(super) fn path(&self) -> PathBuf {
        self.root.join("host-settings-import.json")
    }

    /// # Errors
    /// Returns the retained source snapshot or reports damaged/unsupported import metadata.
    pub fn retained(&self) -> io::Result<Option<HostSettingsImport>> {
        let Some(value) = self.document()? else {
            return Ok(None);
        };
        let invalid =
            || io::Error::other(format!("{}：保留的配置导入格式无效", self.path().display()));
        let bytes = value["source_bytes"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or_else(invalid)
            })
            .collect::<io::Result<Vec<_>>>()?;
        let entries = value["entries"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|v| {
                let status = v["status"].as_str().ok_or_else(invalid)?;
                Ok(ImportedPreference {
                    section: v["section"].as_str().ok_or_else(invalid)?.into(),
                    key: v["key"].as_str().ok_or_else(invalid)?.into(),
                    value: v["value"].as_str().ok_or_else(invalid)?.into(),
                    status: status.into(),
                    effective: entry_effective(v).ok_or_else(invalid)?,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Some(HostSettingsImport {
            source: PathBuf::from(value["source"].as_str().ok_or_else(invalid)?),
            source_bytes: bytes,
            encoding: value["encoding"].as_str().ok_or_else(invalid)?.into(),
            entries,
        }))
    }

    pub(super) fn document(&self) -> io::Result<Option<Value>> {
        let bytes = match fs::read(self.path()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(at_context(format!("无法读取 {}", self.path().display()), e)),
        };
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| {
            at_context(
                format!("无法解析 {}", self.path().display()),
                io::Error::other(e),
            )
        })?;
        if value["version"] != 1 {
            return Err(io::Error::other(format!(
                "{}：不支持的配置导入版本",
                self.path().display()
            )));
        }
        Ok(Some(value))
    }

    pub(super) fn write(&self, value: &Value) -> io::Result<()> {
        let write = || -> io::Result<()> {
            crate::persistence::replace_synced(&self.path(), &serde_json::to_vec_pretty(value)?)
        };
        write().map_err(|error| at_context(format!("无法保存 {}", self.path().display()), error))
    }
}

pub(super) fn entry_effective(entry: &Value) -> Option<bool> {
    match entry.get("effective") {
        Some(flag) => flag.as_bool(),
        // Old v1 receipts stored the parser's choice in the duplicate message.
        None => Some(!entry["status"].as_str()?.starts_with("未生效：重复")),
    }
}

pub(super) fn ranking_options_value(settings: &ProcessRankingSettings) -> Value {
    json!({"transparent_area":settings.transparent_area,"taskbar_tooltip_enabled":settings.taskbar_tooltip_enabled,"floating_tooltip_enabled":settings.floating_tooltip_enabled})
}

pub(super) fn notification_value(value: &NotificationSettings) -> Value {
    json!([
        value.traffic_tip_enable,
        value.traffic_tip_value,
        u8::from(value.traffic_tip_unit == TrafficUnit::Gb),
        value.memory_usage_tip_enable,
        value.memory_tip_value
    ])
}

pub(super) fn floating_value(value: &FloatingSettings) -> Value {
    // DPI is environmental metadata rather than a user preference for reimport protection.
    json!({"visible":value.visible,"always_on_top":value.always_on_top,"locked":value.locked,
        "click_through":value.click_through,"hide_fullscreen":value.hide_fullscreen,
        "taskbar_visible":value.taskbar_visible,"position":value.position})
}

pub(super) fn entries_value(entries: &[ImportedPreference]) -> Value {
    json!(
        entries
            .iter()
            .map(|e| json!({"section":e.section,"key":e.key,"value":e.value,"status":e.status,"effective":e.effective()}))
            .collect::<Vec<_>>()
    )
}

pub(super) fn display_value(settings: &DisplaySettings) -> Value {
    let mut value = json!({"items":settings.items().iter().map(|item| item.key()).collect::<Vec<_>>(), "network":match settings.network_unit() { NetworkUnit::AutomaticBytes => "auto_bytes", NetworkUnit::AutomaticBits => "auto_bits", NetworkUnit::Kibibytes => "kibibytes", NetworkUnit::Mibibytes => "mibibytes" }, "memory":match settings.memory_unit() { MemoryUnit::Percent => "percent",MemoryUnit::Mebibytes => "mebibytes",MemoryUnit::Gibibytes => "gibibytes" }, "refresh_ms":settings.refresh_ms()});
    // Keep old receipts comparable until an explicit nondefault CPU method is selected.
    if settings.cpu_usage_method() != crate::monitor::CpuUsageMethod::default() {
        value["cpu_usage_method"] = json!(settings.cpu_usage_method());
    }
    // Omit the default automatic choice so receipts from before GPU selection
    // remain comparable; an explicit later choice still protects the whole group.
    if let Some(device) = settings.gpu_device() {
        value["gpu_device"] = json!(device);
    }
    // Default Total is omitted for receipts written before disk selection existed.
    if let Some(device) = settings.disk_device() {
        value["disk_device"] = json!(device);
    }
    if let Some(target) = settings.taskbar_target() {
        value["taskbar_target"] = json!(target);
    }
    if settings.native_taskbar_position() != NativeTaskbarPosition::default() {
        value["native_taskbar_position"] = json!(settings.native_taskbar_position());
    }
    value
}
