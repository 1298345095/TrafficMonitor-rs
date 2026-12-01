//! Theme selection policy; the manual skin and its overrides remain independent.
use super::{SkinSettings, invalid};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinThemeSettings {
    pub auto_adapt: bool,
    pub dark_directory: Option<PathBuf>,
    pub light_directory: Option<PathBuf>,
}
impl SkinThemeSettings {
    /// Selects a theme target without mutating the explicit manual choice.
    /// # Errors
    /// Reports an unconfigured target. Resource validation remains with the existing loader.
    pub fn selection(&self, manual: &SkinSettings, light: bool) -> io::Result<SkinSettings> {
        let mut selected = manual.clone();
        if self.auto_adapt {
            let directory = Some(
                if light {
                    &self.light_directory
                } else {
                    &self.dark_directory
                }
                .clone()
                .ok_or_else(|| {
                    invalid(if light {
                        "尚未选择浅色主题皮肤目录"
                    } else {
                        "尚未选择深色主题皮肤目录"
                    })
                })?,
            );
            if manual.profiles.is_empty() {
                // Preserve the former global override policy until per-skin choices are made.
                selected.directory = directory;
            } else {
                selected.select_directory(directory)?;
            }
        }
        Ok(selected)
    }
}
pub struct SkinThemeStore {
    path: PathBuf,
}
impl SkinThemeStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("skin-theme-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Reports unreadable or invalid native preferences.
    pub fn load(&self) -> io::Result<SkinThemeSettings> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(SkinThemeSettings::default());
            }
            Err(e) => return Err(e),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if value["version"] != 1 {
            return Err(invalid("不支持的主题皮肤设置版本"));
        }
        Ok(serde_json::from_value(value["settings"].clone())?)
    }
    /// # Errors
    /// Reports write errors and leaves prior preferences intact.
    pub fn save(&self, settings: &SkinThemeSettings) -> io::Result<()> {
        let mut settings = settings.clone();
        for directory in [&mut settings.dark_directory, &mut settings.light_directory]
            .into_iter()
            .flatten()
        {
            if directory.is_relative() {
                *directory = std::env::current_dir()?.join(&*directory);
            }
        }
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(&serde_json::to_vec_pretty(
                &serde_json::json!({"version":1,"settings":settings}),
            )?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}

/// Uses the same host-relative `skins/name` identity as `skin_selected`, never a fuzzy match.
pub(crate) fn imported_directory(source: &Path, raw: &str) -> io::Result<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let name = normalized.strip_prefix("./skins/").unwrap_or(&normalized);
    let name = name.strip_prefix('/').unwrap_or(name);
    let name = Path::new(name);
    if name.as_os_str().is_empty()
        || name
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid("皮肤名称必须是 skins 目录中的相对名称，原值已保留"));
    }
    Ok(source
        .parent()
        .unwrap_or(Path::new("."))
        .join("skins")
        .join(name))
}
