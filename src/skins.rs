//! Read-only compatibility with `CSkinFile` at Lite baseline 930f1753.
mod catalog;
pub use catalog::bundled_skins;
pub(crate) mod image;
mod preferences;
mod render;
mod theme;
pub use preferences::{SkinItemOverride, SkinProfile};
mod xml;
use crate::{
    display_settings::{DisplayContent, MonitorItem},
    host_settings::HostSettingsImport,
};
pub(crate) use render::PngRenderer;
pub use render::RenderedSkin;
pub(crate) use render::Surface;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
pub(crate) use theme::imported_directory;
pub use theme::{SkinThemeSettings, SkinThemeStore};

pub const CHOOSE_SKIN: u16 = 42300;
pub const LARGE_SKIN: u16 = 42301;
pub const RESET_SKIN: u16 = 42302;
pub const SKIN_ITEMS: [MonitorItem; 4] = [
    MonitorItem::Upload,
    MonitorItem::Download,
    MonitorItem::Cpu,
    MonitorItem::Memory,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinFont {
    pub name: String,
    pub points: i32,
    pub style: u8,
}
impl Default for SkinFont {
    fn default() -> Self {
        Self {
            name: "微软雅黑".into(),
            points: 10,
            style: 0,
        }
    }
}
#[derive(Clone, Debug)]
pub struct LayoutItem {
    pub item: Option<MonitorItem>,
    pub key: String,
    pub plugin_id: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub align: u8,
    pub show: bool,
}
#[derive(Clone, Debug)]
pub struct SkinLayout {
    pub width: i32,
    pub height: i32,
    pub items: Vec<LayoutItem>,
}
#[derive(Clone, Debug)]
pub struct LegacySkin {
    pub directory: PathBuf,
    pub large: SkinLayout,
    pub small: SkinLayout,
    pub text_height: i32,
    pub no_label: bool,
    pub font: SkinFont,
    pub colors: [u32; 4],
    pub labels: [String; 4],
    pub background_large: PathBuf,
    pub background_small: PathBuf,
    pub warnings: Vec<String>,
    pub png: bool,
    item_colors: BTreeMap<String, u32>,
    item_labels: BTreeMap<String, String>,
}
impl LegacySkin {
    /// Reads the original XML/INI and fixed PNG/BMP resources without modifying any skin bytes.
    /// # Errors
    /// Identifies missing/unsupported resources and invalid configuration values.
    #[allow(
        clippy::too_many_lines,
        reason = "one compatibility read keeps the original INI defaults and resources visible together"
    )]
    pub fn read(directory: &Path) -> io::Result<Self> {
        let directory = fs::canonicalize(directory).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("无法打开皮肤目录 {}：{error}", directory.display()),
            )
        })?;
        if directory.join("skin.xml").exists() {
            return Self::read_xml(directory);
        }
        let ini = HostSettingsImport::read(&directory.join("skin.ini"))?;
        let get = |section: &str, key: &str| ini.get(section, key);
        let number = |section: &str, key: &str, default: i32| -> io::Result<i32> {
            get(section, key).map_or(Ok(default), |v| {
                v.parse()
                    .map_err(|_| invalid(format!("[{section}] {key} 须为整数")))
            })
        };
        let boolean = |section: &str, key: &str, default: bool| -> io::Result<bool> {
            get(section, key).map_or(Ok(default), |v| {
                parse_bool(v)
                    .ok_or_else(|| invalid(format!("[{section}] {key} 须为 true、false 或整数")))
            })
        };
        let mut layouts = Vec::new();
        for (suffix, height, up_y, cpu_y, more) in [("l", 43, 2, 21, true), ("s", 28, 4, 0, false)]
        {
            let width = number("layout", &format!("width_{suffix}"), 220)?;
            let height = number("layout", &format!("height_{suffix}"), height)?;
            if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
                return Err(invalid("皮肤尺寸须为 1–8192 像素"));
            }
            let mut items = Vec::new();
            for (index, key) in ["up", "down", "cpu", "memory"].iter().enumerate() {
                let x = number(
                    "layout",
                    &format!("{key}_x_{suffix}"),
                    if !more && index >= 2 {
                        0
                    } else if index % 2 == 0 {
                        6
                    } else {
                        114
                    },
                )?;
                let y = number(
                    "layout",
                    &format!("{key}_y_{suffix}"),
                    if index < 2 { up_y } else { cpu_y },
                )?;
                let width = number(
                    "layout",
                    &format!("{key}_width_{suffix}"),
                    if !more && index >= 2 {
                        0
                    } else if index % 2 == 0 {
                        108
                    } else {
                        110
                    },
                )?;
                let align = number("layout", &format!("{key}_align_{suffix}"), 0)?;
                if !(-8192..=8192).contains(&x)
                    || !(-8192..=8192).contains(&y)
                    || !(0..=8192).contains(&width)
                    || !(0..=3).contains(&align)
                {
                    return Err(invalid(format!("{key}_{suffix} 的位置、宽度或对齐无效")));
                }
                items.push(LayoutItem {
                    item: Some(SKIN_ITEMS[index]),
                    key: (*key).into(),
                    plugin_id: None,
                    x,
                    y,
                    width,
                    align: u8::try_from(align).map_err(|_| invalid("无效对齐"))?,
                    show: boolean("layout", &format!("show_{key}_{suffix}"), index < 2 || more)?,
                });
            }
            layouts.push(SkinLayout {
                width,
                height,
                items,
            });
        }
        let text_height = number("layout", "text_height", 20)?;
        if !(1..=1024).contains(&text_height) {
            return Err(invalid("text_height 须为 1–1024"));
        }
        let font = font_from(&ini, "skin")?.unwrap_or_default();
        let colors = colors_from(&ini, "skin", 0)?.unwrap_or([0; 4]);
        let labels = ["up", "down", "cpu", "memory"].map(|key| {
            get("skin", &format!("{key}_string")).map_or_else(|| default_label(key), str::to_owned)
        });
        let (background_large, background_small, png, mut warnings) = backgrounds(&directory)?;
        warnings.extend(
            ini.entries
                .iter()
                .filter(|e| {
                    e.section == "layout"
                        && e.key.starts_with("show_")
                        && !["show_up_", "show_down_", "show_cpu_", "show_memory_"]
                            .iter()
                            .any(|key| e.key.starts_with(key))
                })
                .map(|e| format!("未知监控项 {}；INI 基准仅支持上传、下载、CPU、内存", e.key))
                .collect::<Vec<_>>(),
        );
        Ok(Self {
            directory,
            large: layouts.remove(0),
            small: layouts.remove(0),
            text_height,
            no_label: boolean("layout", "no_text", false)?,
            font,
            colors,
            labels,
            background_large,
            background_small,
            warnings,
            png,
            item_colors: BTreeMap::new(),
            item_labels: BTreeMap::new(),
        })
    }
    #[must_use]
    pub fn layout(&self, large: bool) -> &SkinLayout {
        if large { &self.large } else { &self.small }
    }
    #[must_use]
    pub fn monitor_items(&self) -> Vec<MonitorItem> {
        let mut items = Vec::new();
        for item in self
            .large
            .items
            .iter()
            .chain(&self.small.items)
            .filter_map(|p| p.item)
        {
            if !items.contains(&item) {
                items.push(item);
            }
        }
        items
    }

    #[must_use]
    pub fn default_label(&self, item: MonitorItem) -> String {
        if let Some(i) = SKIN_ITEMS.iter().position(|value| *value == item) {
            return self.labels[i].clone();
        }
        self.large
            .items
            .iter()
            .chain(&self.small.items)
            .find(|placement| placement.item == Some(item))
            .and_then(|placement| self.item_labels.get(&placement.key).cloned())
            .unwrap_or_else(|| format!("{}: ", item.label()))
    }

    #[must_use]
    pub fn default_color(&self, item: MonitorItem) -> u32 {
        if let Some(i) = SKIN_ITEMS.iter().position(|value| *value == item) {
            return self.colors[i];
        }
        self.large
            .items
            .iter()
            .chain(&self.small.items)
            .find(|placement| placement.item == Some(item))
            .and_then(|placement| self.item_colors.get(&placement.key).copied())
            .unwrap_or(self.colors[0])
    }
    #[must_use]
    pub fn text(&self, content: &DisplayContent, settings: &SkinSettings) -> Vec<SkinText> {
        self.layout(settings.large)
            .items
            .iter()
            .filter(|p| p.show)
            .map(|p| {
                let metric = content.items().iter().find(|v| Some(v.item) == p.item);
                let index = SKIN_ITEMS.iter().position(|item| Some(*item) == p.item);
                SkinText {
                    placement: p.clone(),
                    label: if self.no_label {
                        String::new()
                    } else {
                        p.item
                            .and_then(|item| settings.label_override(item))
                            .map_or_else(
                                || {
                                    index.map_or_else(
                                        || {
                                            self.item_labels
                                                .get(&p.key)
                                                .cloned()
                                                .unwrap_or_else(|| format!("{}: ", p.key))
                                        },
                                        |i| {
                                            settings.labels.as_ref().unwrap_or(&self.labels)[i]
                                                .clone()
                                        },
                                    )
                                },
                                str::to_owned,
                            )
                    },
                    value: metric.map_or_else(
                        || crate::localization::text("ui.unavailable").into(),
                        |v| v.value.clone(),
                    ),
                    color: p
                        .item
                        .and_then(|item| settings.color_override(item))
                        .unwrap_or_else(|| {
                            index.map_or_else(
                                || {
                                    self.item_colors
                                        .get(&p.key)
                                        .copied()
                                        .unwrap_or(self.colors[0])
                                },
                                |i| settings.colors.unwrap_or(self.colors)[i],
                            )
                        }),
                }
            })
            .collect()
    }
}
fn backgrounds(directory: &Path) -> io::Result<(PathBuf, PathBuf, bool, Vec<String>)> {
    let large_png = directory.join("background_l.png");
    let small_png = directory.join("background.png");
    let mut warnings = Vec::new();
    if large_png.exists() || small_png.exists() {
        let result = image::Image::load(&large_png).and_then(|_| image::Image::load(&small_png));
        match result {
            Ok(_) => return Ok((large_png, small_png, true, warnings)),
            Err(error) => warnings.push(error.to_string()),
        }
    }
    let large = directory.join("background_l.bmp");
    let small = directory.join("background.bmp");
    for path in [&large, &small] {
        let bytes = fs::read(path).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("无法读取 {}：{e} {}", path.display(), warnings.join("；")),
            )
        })?;
        if bytes.len() < 54 || &bytes[..2] != b"BM" {
            return Err(invalid(format!(
                "{} 不是有效 BMP 背景；{}",
                path.display(),
                warnings.join("；")
            )));
        }
    }
    Ok((large, small, false, warnings))
}
#[derive(Clone, Debug)]
pub struct SkinText {
    pub placement: LayoutItem,
    pub label: String,
    pub value: String,
    pub color: u32,
}
impl SkinText {
    /// A display-only fallback for a measured overflowing rate; labels and units stay intact.
    pub(crate) fn rounded_rate_value(&self) -> Option<String> {
        if !matches!(
            self.placement.item,
            Some(
                MonitorItem::Upload
                    | MonitorItem::Download
                    | MonitorItem::TotalSpeed
                    | MonitorItem::ProcessUpload
                    | MonitorItem::ProcessDownload
            )
        ) {
            return None;
        }
        let (number, unit) = self.value.split_once(' ')?;
        if !number.contains('.') {
            return None;
        }
        let number: f64 = number.parse().ok()?;
        Some(format!("{:.0} {unit}", number.round()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinSettings {
    pub directory: Option<PathBuf>,
    pub large: bool,
    pub font: Option<SkinFont>,
    pub colors: Option<[u32; 4]>,
    pub labels: Option<[String; 4]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_overrides: BTreeMap<String, SkinItemOverride>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, SkinProfile>,
}
pub struct SkinSettingsStore {
    path: PathBuf,
}
impl SkinSettingsStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("skin-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Returns malformed native preferences or filesystem failures without changing the file.
    pub fn load(&self) -> io::Result<SkinSettings> {
        let bytes = match fs::read(&self.path) {
            Ok(v) => v,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(SkinSettings::default()),
            Err(e) => return Err(e),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if !matches!(value["version"].as_u64(), Some(1 | 2)) {
            return Err(invalid("不支持的皮肤设置版本"));
        }
        let settings: SkinSettings = serde_json::from_value(value["settings"].clone())?;
        settings.validate()?;
        Ok(settings)
    }
    /// # Errors
    /// Returns write errors; incomplete writes leave the old preferences intact.
    pub fn save(&self, settings: &SkinSettings) -> io::Result<()> {
        let mut persisted = settings.clone();
        if let Some(directory) = persisted
            .directory
            .as_mut()
            .filter(|path| path.is_relative())
        {
            *directory = fs::canonicalize(&*directory)?;
        }
        settings.validate()?;
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| {
            let version = if settings.item_overrides.is_empty() && settings.profiles.is_empty() {
                1
            } else {
                2
            };
            file.write_all(&serde_json::to_vec_pretty(
                &serde_json::json!({"version":version,"settings":persisted}),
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
pub(crate) fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        v => v.parse::<i32>().ok().map(|v| v != 0),
    }
}
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn default_label(key: &str) -> String {
    crate::localization::text(match key {
        "up" => "ui.upload_3",
        "down" => "ui.download_3",
        "cpu" => "CPU: ",
        _ => "ui.memory_2",
    })
    .into()
}
pub(crate) fn font_from(ini: &HostSettingsImport, section: &str) -> io::Result<Option<SkinFont>> {
    let get = |key| ini.get(section, key);
    if ["font_name", "font_size", "font_style"]
        .iter()
        .all(|key| get(key).is_none())
    {
        return Ok(None);
    }
    let font = SkinFont {
        name: get("font_name").unwrap_or("微软雅黑").into(),
        points: get("font_size")
            .unwrap_or("10")
            .parse()
            .map_err(|_| invalid("font_size 须为整数"))?,
        style: get("font_style")
            .unwrap_or("0")
            .parse()
            .map_err(|_| invalid("font_style 须为 0–15"))?,
    };
    validate_font(&font)?;
    Ok(Some(font))
}
fn validate_font(font: &SkinFont) -> io::Result<()> {
    if font.name.is_empty()
        || font.name.contains('\0')
        || !(1..=200).contains(&font.points)
        || font.style > 15
    {
        Err(invalid("字体名称、大小 (1–200) 或样式 (0–15) 无效"))
    } else {
        Ok(())
    }
}
pub(crate) fn colors_from(
    ini: &HostSettingsImport,
    section: &str,
    default: u32,
) -> io::Result<Option<[u32; 4]>> {
    let Some(raw) = ini.get(section, "text_color") else {
        return Ok(None);
    };
    let values: Vec<u32> = raw
        .split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            s.trim()
                .parse()
                .map_err(|_| invalid("text_color 须为逗号分隔的 COLORREF 整数"))
        })
        .collect::<io::Result<_>>()?;
    if values.iter().any(|v| *v > 0x00ff_ffff) {
        return Err(invalid("text_color 须为 0–16777215"));
    }
    let each = ini
        .get(section, "specify_each_item_color")
        .map(|v| parse_bool(v).ok_or_else(|| invalid("specify_each_item_color 须为布尔值")))
        .transpose()?;
    let first = values.first().copied().unwrap_or(default);
    Ok(Some(std::array::from_fn(|i| {
        if each.unwrap_or(false) {
            values.get(i).copied().unwrap_or(first)
        } else {
            first
        }
    })))
}
pub(crate) fn import_candidate(
    ini: &HostSettingsImport,
    current: &SkinSettings,
) -> (SkinSettings, Vec<(String, String)>) {
    let mut settings = current.clone();
    let mut keys = Vec::new();
    if let Some(v) = ini.get("config", "show_cpu_memory") {
        if let Some(v) = parse_bool(v) {
            settings.large = v;
            keys.push(("config".into(), "show_cpu_memory".into()));
        }
    }
    let selected = ini.get("config", "skin_selected");
    if let Some(name) = selected {
        let name = name.replace('\\', "/");
        let name = name
            .strip_prefix("./skins/")
            .unwrap_or(&name)
            .trim_matches('/');
        let directory = if name.is_empty() {
            None
        } else {
            Some(
                ini.source
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join("skins")
                    .join(name),
            )
        };
        if settings.select_directory(directory).is_err() {
            return (current.clone(), keys);
        }
        settings.font = None;
        settings.colors = None;
        settings.labels = None;
        settings.item_overrides.clear();
        keys.push(("config".into(), "skin_selected".into()));
        let section = format!("skin_{name}");
        let font = font_from(ini, &section);
        let font_valid = font.is_ok();
        settings.font = font.ok().flatten();
        let colors = colors_from(ini, &section, 16384);
        let colors_valid = colors.is_ok();
        settings.colors = colors.ok().flatten();
        let names = ["up", "down", "cpu", "memory"];
        if names
            .iter()
            .any(|key| ini.get(&section, &format!("{key}_string")).is_some())
        {
            settings.labels = Some(names.map(|key| {
                ini.get(&section, &format!("{key}_string"))
                    .map_or_else(|| default_label(key), str::to_owned)
            }));
        }
        for entry in &ini.entries {
            if entry.section == section
                && [
                    "font_name",
                    "font_size",
                    "font_style",
                    "text_color",
                    "specify_each_item_color",
                    "up_string",
                    "down_string",
                    "cpu_string",
                    "memory_string",
                ]
                .contains(&entry.key.as_str())
                && (!entry.key.starts_with("font_") || font_valid)
                && (!matches!(entry.key.as_str(), "text_color" | "specify_each_item_color")
                    || colors_valid)
            {
                keys.push((section.clone(), entry.key.clone()));
            }
        }
    }
    (settings, keys)
}
