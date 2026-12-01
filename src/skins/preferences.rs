//! Per-skin user appearances; old four-item preferences retain their serialized shape.
use super::{SKIN_ITEMS, SkinFont, SkinSettings, invalid, validate_font};
use crate::display_settings::MonitorItem;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinItemOverride {
    pub label: Option<String>,
    pub color: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinProfile {
    #[serde(default)]
    pub directory: Option<PathBuf>,
    pub font: Option<SkinFont>,
    pub colors: Option<[u32; 4]>,
    pub labels: Option<[String; 4]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_overrides: BTreeMap<String, SkinItemOverride>,
}

impl SkinSettings {
    /// Changes the draft's selected skin, retaining all other skin drafts until explicit save.
    /// # Errors
    /// Reports a relative path that cannot be resolved against the current directory.
    pub fn select_directory(&mut self, directory: Option<PathBuf>) -> io::Result<()> {
        let current = profile_key(self.directory.as_deref())?;
        let next = profile_key(directory.as_deref())?;
        if current != next {
            let profile = self.profile();
            if profile != SkinProfile::default() {
                self.profiles.insert(current, profile);
            }
            let profile = self.profiles.get(&next).cloned().unwrap_or_default();
            self.font = profile.font;
            self.colors = profile.colors;
            self.labels = profile.labels;
            self.item_overrides = profile.item_overrides;
        }
        self.directory = directory;
        Ok(())
    }

    fn profile(&self) -> SkinProfile {
        SkinProfile {
            directory: self.directory.clone(),
            font: self.font.clone(),
            colors: self.colors,
            labels: self.labels.clone(),
            item_overrides: self.item_overrides.clone(),
        }
    }

    #[must_use]
    pub fn label_override(&self, item: MonitorItem) -> Option<&str> {
        self.item_overrides
            .get(item.key())
            .and_then(|value| value.label.as_deref())
            .or_else(|| {
                SKIN_ITEMS
                    .iter()
                    .position(|value| *value == item)
                    .and_then(|i| self.labels.as_ref().map(|labels| labels[i].as_str()))
            })
    }
    #[must_use]
    pub fn color_override(&self, item: MonitorItem) -> Option<u32> {
        self.item_overrides
            .get(item.key())
            .and_then(|value| value.color)
            .or_else(|| {
                SKIN_ITEMS
                    .iter()
                    .position(|value| *value == item)
                    .and_then(|i| self.colors.map(|colors| colors[i]))
            })
    }
    pub fn set_label_override(&mut self, item: MonitorItem, label: String) {
        if let Some(i) = SKIN_ITEMS.iter().position(|value| *value == item) {
            self.labels.get_or_insert_with(|| {
                ["上传: ", "下载: ", "CPU: ", "内存: "].map(str::to_owned)
            })[i] = label;
            if let Some(value) = self.item_overrides.get_mut(item.key()) {
                value.label = None;
            }
        } else {
            self.item_overrides
                .entry(item.key().into())
                .or_default()
                .label = Some(label);
        }
    }
    pub fn set_color_override(&mut self, item: MonitorItem, color: u32) {
        if let Some(i) = SKIN_ITEMS.iter().position(|value| *value == item) {
            self.colors.get_or_insert([0; 4])[i] = color;
            if let Some(value) = self.item_overrides.get_mut(item.key()) {
                value.color = None;
            }
        } else {
            self.item_overrides
                .entry(item.key().into())
                .or_default()
                .color = Some(color);
        }
    }
    #[must_use]
    pub fn has_label_overrides(&self) -> bool {
        self.labels.is_some() || self.item_overrides.values().any(|v| v.label.is_some())
    }
    #[must_use]
    pub fn has_color_overrides(&self) -> bool {
        self.colors.is_some() || self.item_overrides.values().any(|v| v.color.is_some())
    }
    pub fn clear_labels(&mut self) {
        self.labels = None;
        for value in self.item_overrides.values_mut() {
            value.label = None;
        }
        self.item_overrides.retain(|_, v| v.color.is_some());
    }
    pub fn clear_colors(&mut self) {
        self.colors = None;
        for value in self.item_overrides.values_mut() {
            value.color = None;
        }
        self.item_overrides.retain(|_, v| v.label.is_some());
    }
    /// # Errors
    /// Rejects invalid fonts, colors, labels and monitor identities without replacing preferences.
    pub fn validate(&self) -> io::Result<()> {
        validate_profile(&self.profile())?;
        for profile in self.profiles.values() {
            validate_profile(profile)?;
        }
        Ok(())
    }
}

fn validate_profile(profile: &SkinProfile) -> io::Result<()> {
    if let Some(font) = &profile.font {
        validate_font(font)?;
    }
    if profile
        .colors
        .is_some_and(|colors| colors.iter().any(|color| *color > 0x00ff_ffff))
    {
        return Err(invalid("皮肤颜色须为 COLORREF 整数"));
    }
    let labels = profile.labels.iter().flatten().map(String::as_str).chain(
        profile
            .item_overrides
            .values()
            .filter_map(|value| value.label.as_deref()),
    );
    if labels
        .into_iter()
        .any(|label| label.contains('\0') || label.encode_utf16().count() > 1024)
    {
        return Err(invalid(
            "皮肤标签不能包含 NUL，且最多 1024 个 UTF-16 代码单元",
        ));
    }
    for (key, value) in &profile.item_overrides {
        if !MonitorItem::ALL.iter().any(|item| item.key() == key)
            || value.color.is_some_and(|color| color > 0x00ff_ffff)
        {
            return Err(invalid("皮肤监控项或颜色无效"));
        }
    }
    Ok(())
}

fn profile_key(directory: Option<&Path>) -> io::Result<String> {
    let Some(directory) = directory else {
        return Ok("default".into());
    };
    // Existing aliases bind to the same resource; missing theme paths retain an absolute identity.
    let directory = fs::canonicalize(directory).or_else(|_| std::path::absolute(directory))?;
    let path = directory.to_string_lossy().replace('/', "\\");
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    Ok(format!(
        "path:{}",
        path.trim_end_matches('\\').to_lowercase()
    ))
}
