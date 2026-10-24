//! The display switch only; download/update/proxy management belongs to ticket 40.
use std::{
    fs,
    io::{self, Write as _},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeoSettings {
    pub enabled: bool,
}
impl Default for GeoSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}
impl GeoSettings {
    /// # Errors
    /// Reports unreadable, malformed or unsupported preferences without changing them.
    pub fn load(root: &Path) -> io::Result<Self> {
        let value = read(root)?;
        value
            .get("enabled")
            .and_then(serde_json::Value::as_bool)
            .map(|enabled| Self { enabled })
            .ok_or_else(|| io::Error::other("归属地显示设置无效"))
    }
    /// # Errors
    /// Reports persistence failures; existing preferences remain intact on validation failure.
    pub fn save(self, root: &Path) -> io::Result<()> {
        let mut value = read(root)?;
        value["enabled"] = self.enabled.into();
        write(root, &value)
    }
}

pub(super) fn write(root: &Path, value: &serde_json::Value) -> io::Result<()> {
    let path = root.join("geolocation-settings.json");
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub(super) fn read(root: &Path) -> io::Result<serde_json::Value> {
    let bytes = match fs::read(root.join("geolocation-settings.json")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(serde_json::json!({ "version": 1, "enabled": true }));
        }
        Err(error) => return Err(error),
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    if value["version"] != 1 || value["enabled"].as_bool().is_none() {
        return Err(io::Error::other("归属地设置格式或版本无效；原文件保留。"));
    }
    Ok(value)
}
