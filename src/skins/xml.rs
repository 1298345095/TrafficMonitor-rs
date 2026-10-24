use super::{LayoutItem, LegacySkin, SkinFont, SkinLayout, backgrounds, default_label, invalid};
use crate::display_settings::MonitorItem;
use roxmltree::Node;
use std::{collections::BTreeMap, fs, io, path::PathBuf};

// AllDisplayItems is ordered by DisplayItem's enum, with temperature entries absent in Lite.
const LITE_ORDER: [&str; 9] = [
    "up",
    "down",
    "cpu",
    "memory",
    "gpu",
    "hdd",
    "total_speed",
    "cpu_freq",
    "today_traffic",
];

fn binding(key: &str) -> Option<MonitorItem> {
    match key {
        "up" => Some(MonitorItem::Upload),
        "down" => Some(MonitorItem::Download),
        "cpu" => Some(MonitorItem::Cpu),
        "memory" => Some(MonitorItem::Memory),
        "gpu" => Some(MonitorItem::Gpu),
        "hdd" => Some(MonitorItem::Disk),
        "cpu_freq" => Some(MonitorItem::CpuFrequency),
        "total_speed" => Some(MonitorItem::TotalSpeed),
        "today_traffic" => Some(MonitorItem::TodayTraffic),
        _ => None,
    }
}
fn number(node: Node<'_, '_>, key: &str, default: i32) -> io::Result<i32> {
    node.attribute(key).map_or(Ok(default), |text| {
        text.parse().map_err(|_| {
            let p = node.document().text_pos_at(node.range().start);
            invalid(format!(
                "skin.xml:{}:{} <{}> {key} 须为整数",
                p.row,
                p.col,
                node.tag_name().name()
            ))
        })
    })
}
fn boolean(text: &str) -> bool {
    !text.is_empty() && text != "0"
}
fn layout(node: Node<'_, '_>, plugins: &BTreeMap<String, String>) -> io::Result<SkinLayout> {
    let width = number(node, "width", 0)?;
    let height = number(node, "height", 0)?;
    if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
        return Err(invalid(format!(
            "skin.xml <{}> 尺寸须为 1–8192",
            node.tag_name().name()
        )));
    }
    let mut items = Vec::<LayoutItem>::new();
    for child in node.children().filter(Node::is_element) {
        let key = child.tag_name().name();
        let (x, y, w, align) = (
            number(child, "x", 0)?,
            number(child, "y", 0)?,
            number(child, "width", 0)?,
            number(child, "align", 0)?,
        );
        if !(-8192..=8192).contains(&x)
            || !(-8192..=8192).contains(&y)
            || !(0..=8192).contains(&w)
            || !(0..=3).contains(&align)
        {
            return Err(invalid(format!("skin.xml <{key}> 的位置、宽度或对齐无效")));
        }
        // Repeated nodes overwrite the same original map entry.
        items.retain(|p| p.key != key);
        items.push(LayoutItem {
            item: binding(key),
            key: key.into(),
            plugin_id: plugins.get(key).cloned(),
            x,
            y,
            width: w,
            align: u8::try_from(align).map_err(|_| invalid("无效对齐"))?,
            show: boolean(child.attribute("show").unwrap_or("")),
        });
    }
    items.sort_by_key(|p| {
        LITE_ORDER
            .iter()
            .position(|key| *key == p.key)
            .unwrap_or(LITE_ORDER.len())
    });
    Ok(SkinLayout {
        width,
        height,
        items,
    })
}
impl LegacySkin {
    #[allow(
        clippy::too_many_lines,
        reason = "XML sections share one original skin definition and error context"
    )]
    pub(super) fn read_xml(directory: PathBuf) -> io::Result<Self> {
        let source = directory.join("skin.xml");
        let bytes = fs::read_to_string(&source)
            .map_err(|e| io::Error::new(e.kind(), format!("{}：{e}", source.display())))?;
        let doc = roxmltree::Document::parse(&bytes).map_err(|e| {
            invalid(format!(
                "{}:{}:{}：{e}",
                source.display(),
                e.pos().row,
                e.pos().col
            ))
        })?;
        let root = doc.root_element();
        let mut labels = BTreeMap::new();
        let mut plugins = BTreeMap::new();
        let mut color_values = Vec::new();
        let mut each_color = false;
        let mut font = SkinFont::default();
        for section in root.children().filter(Node::is_element) {
            match section.tag_name().name() {
                "skin" => {
                    for field in section.children().filter(Node::is_element) {
                        let text = field.text().unwrap_or("");
                        match field.tag_name().name() {
                            "display_text" => {
                                for label in field.children().filter(Node::is_element) {
                                    labels.insert(
                                        label.tag_name().name().into(),
                                        label.text().unwrap_or("").into(),
                                    );
                                }
                            }
                            "text_color" => {
                                for color in text.split(',').filter(|s| !s.trim().is_empty()) {
                                    color_values.push(color.trim().parse::<u32>().map_err(
                                        |_| invalid("skin.xml text_color 须为 COLORREF 整数"),
                                    )?);
                                }
                            }
                            "specify_each_item_color" => each_color = boolean(text),
                            "font" => {
                                let name = field.attribute("name").unwrap_or("");
                                let points = number(field, "size", 0)?;
                                let style = number(field, "style", 0)?;
                                if !name.is_empty() && points > 0 {
                                    if points > 200 || !(0..=15).contains(&style) {
                                        return Err(invalid(
                                            "skin.xml font 字号须为1–200，样式为0–15",
                                        ));
                                    }
                                    font = SkinFont {
                                        name: name.into(),
                                        points,
                                        style: u8::try_from(style)
                                            .map_err(|_| invalid("无效字体样式"))?,
                                    };
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "plugin_map" => {
                    for plugin in section.children().filter(Node::is_element) {
                        plugins.insert(
                            plugin.tag_name().name().into(),
                            plugin.text().unwrap_or("").into(),
                        );
                    }
                }
                _ => {}
            }
        }
        let mut large = None;
        let mut small = None;
        let mut text_height = 0;
        let mut no_label = false;
        for section in root.children().filter(|n| n.has_tag_name("layout")) {
            text_height = number(section, "text_height", 0)?;
            no_label = boolean(section.attribute("no_label").unwrap_or(""));
            for child in section.children().filter(Node::is_element) {
                match child.tag_name().name() {
                    "layout_l" => large = Some(layout(child, &plugins)?),
                    "layout_s" => small = Some(layout(child, &plugins)?),
                    _ => {}
                }
            }
        }
        if !(1..=1024).contains(&text_height) {
            return Err(invalid("skin.xml layout text_height 须为1–1024"));
        }
        let large = large.ok_or_else(|| invalid("skin.xml 缺少 layout_l"))?;
        let small = small.ok_or_else(|| invalid("skin.xml 缺少 layout_s"))?;
        let first = color_values.first().copied().unwrap_or(0);
        let item_colors = LITE_ORDER
            .iter()
            .enumerate()
            .map(|(i, key)| {
                (
                    (*key).into(),
                    if each_color {
                        color_values.get(i).copied().unwrap_or(first)
                    } else {
                        first
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let colors = std::array::from_fn(|i| item_colors[LITE_ORDER[i]]);
        let basic_labels = std::array::from_fn(|i| {
            labels
                .get(LITE_ORDER[i])
                .cloned()
                .unwrap_or_else(|| default_label(LITE_ORDER[i]))
        });
        for (key, label) in [
            ("gpu", "显卡: "),
            ("hdd", "硬盘: "),
            ("cpu_freq", "CPU频率: "),
            ("total_speed", "↑↓: "),
            ("today_traffic", "总流量: "),
        ] {
            labels
                .entry(key.into())
                .or_insert_with(|| crate::localization::text(label).into());
        }
        let (background_large, background_small, png, mut warnings) = backgrounds(&directory)?;
        for p in large
            .items
            .iter()
            .chain(&small.items)
            .filter(|p| p.item.is_none())
        {
            let warning = format!(
                "监控项 {}{} 尚不可用；保留原布局",
                p.key,
                p.plugin_id
                    .as_ref()
                    .map_or(String::new(), |id| format!("（{id}）"))
            );
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
        Ok(Self {
            directory,
            large,
            small,
            text_height,
            no_label,
            font,
            colors,
            labels: basic_labels,
            background_large,
            background_small,
            warnings,
            png,
            item_colors,
            item_labels: labels,
        })
    }
}
