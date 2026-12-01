//! Draft-only skin and taskbar editors. The desktop remains the runtime owner.
use super::{
    Border, Button, ButtonStyle, Color, ColorPicker, ComboBox, Command, DialogInput, DialogWindow,
    Expander, Feature, HorizontalAlignment, NumberBox, NumberBoxSpinButtonPlacementMode,
    Orientation, StackPanel, TextBlock, TextBox, Thickness, ToggleSwitch, View, ViewContext, forms,
    info, mpsc, request, tr,
};
use std::{collections::BTreeSet, path::PathBuf};
use traffic_monitor_rs::{
    display_settings::MonitorItem,
    skins::{SkinFont, SkinSettings, SkinSettingsStore, SkinThemeSettings, SkinThemeStore},
    taskbar_appearance::{Appearance, AppearanceStore, MemoryFormat, SpeedUnit},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Directory,
    DarkDirectory,
    LightDirectory,
    Large,
    AutoTheme,
    FontOverride,
    Font,
    Points,
    Bold,
    Italic,
    Underline,
    Strike,
    ColorsOverride,
    LabelsOverride,
    Label(usize),
    Item(usize, usize),
    Background,
    Transparent,
    GraphColor,
    PerItem,
    Short,
    HideUnit,
    HidePercent,
    Space,
    Speed,
    Memory,
    Utilization,
    Network,
    Scrolling,
    Dashed,
    NetworkMax,
    NetworkMib,
    Horizontal,
    RightAlign,
    Digits,
    ItemSpace,
    Margin,
    Left,
    Top,
    Preset,
    DarkPreset,
    LightPreset,
    Follow,
    AutoSave,
    GraphFollow,
}
#[derive(Clone)]
pub enum Message {
    Text(Field, String),
    Toggle(Field, bool),
    Number(Field, Option<f64>),
    Select(Field, Option<usize>),
    Color(Field, Color),
    Pick(Field),
    ApplyPreset,
    StorePreset,
    Reset,
    Save,
}
pub struct Editor {
    skin: SkinSettings,
    theme: SkinThemeSettings,
    appearance: Appearance,
    loaded: bool,
    invalid: BTreeSet<Field>,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    status: String,
    error: bool,
    selected_color: Option<Field>,
}
impl Editor {
    pub fn new(snapshot: &super::super::Snapshot, feature: Feature) -> Self {
        let mut value = Self {
            skin: SkinSettings::default(),
            theme: SkinThemeSettings::default(),
            appearance: Appearance::default(),
            loaded: true,
            invalid: BTreeSet::new(),
            pending: None,
            status: String::new(),
            error: false,
            selected_color: None,
        };
        if let Some(root) = snapshot.root.as_deref() {
            let result = if feature == Feature::Skin {
                SkinSettingsStore::new(root).load().and_then(|skin| {
                    value.skin = skin;
                    SkinThemeStore::new(root)
                        .load()
                        .map(|theme| value.theme = theme)
                })
            } else {
                AppearanceStore::new(root)
                    .load()
                    .map(|appearance| value.appearance = appearance)
            };
            if let Err(error) = result {
                value.loaded = false;
                value.error = true;
                value.status = error.to_string();
            }
        }
        value
    }
    pub fn needs_poll(&self) -> bool {
        self.pending.is_some()
    }
    pub fn poll(&mut self) {
        if let Some(result) = self
            .pending
            .as_ref()
            .and_then(|pending| pending.try_recv().ok())
        {
            self.pending = None;
            self.error = result.is_err();
            self.status = result.unwrap_or_else(|error| error);
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "typed skin and taskbar fields share candidate validation"
    )]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "NumberBox values are integral and checked against the destination field range before conversion"
    )]
    pub fn update(&mut self, message: Message, input: &DialogInput) {
        let skin = input.feature == Feature::Skin;
        match message {
            Message::Text(field, value) => match field {
                Field::Directory => self.skin.directory = path(&value),
                Field::DarkDirectory => self.theme.dark_directory = path(&value),
                Field::LightDirectory => self.theme.light_directory = path(&value),
                Field::Font => {
                    if skin {
                        if let Some(font) = &mut self.skin.font {
                            font.name = value;
                        }
                    } else {
                        self.appearance.font.face = value;
                    }
                }
                Field::Label(index) => {
                    if skin {
                        if let Some(labels) = &mut self.skin.labels {
                            labels[index] = value;
                        }
                    } else {
                        self.appearance.items[index].label = (!value.is_empty()).then_some(value);
                    }
                }
                _ => {}
            },
            Message::Toggle(field, value) => {
                let target = match field {
                    Field::Large => Some(&mut self.skin.large),
                    Field::AutoTheme => Some(&mut self.theme.auto_adapt),
                    Field::PerItem => Some(&mut self.appearance.colors.per_item),
                    Field::Short => Some(&mut self.appearance.format.short),
                    Field::HideUnit => Some(&mut self.appearance.format.hide_unit),
                    Field::HidePercent => Some(&mut self.appearance.format.hide_percent),
                    Field::Space => Some(&mut self.appearance.format.space),
                    Field::Utilization => Some(&mut self.appearance.graph.utilization),
                    Field::Network => Some(&mut self.appearance.graph.network),
                    Field::Scrolling => Some(&mut self.appearance.graph.scrolling),
                    Field::Dashed => Some(&mut self.appearance.graph.dashed_box),
                    Field::NetworkMib => Some(&mut self.appearance.graph.network_mib),
                    Field::Horizontal => Some(&mut self.appearance.layout.horizontal),
                    Field::RightAlign => Some(&mut self.appearance.layout.right_align),
                    Field::Follow => Some(&mut self.appearance.follow_system),
                    Field::AutoSave => Some(&mut self.appearance.auto_save_preset),
                    Field::GraphFollow => Some(&mut self.appearance.graph_follow_system),
                    _ => None,
                };
                if let Some(target) = target {
                    *target = value;
                    return;
                }
                match field {
                    Field::FontOverride => {
                        self.skin.font = value.then(|| SkinFont {
                            name: "Segoe UI".into(),
                            points: 10,
                            style: 0,
                        });
                    }
                    Field::ColorsOverride => self.skin.colors = value.then_some([0; 4]),
                    Field::LabelsOverride => {
                        self.skin.labels = value
                            .then(|| ["上传: ", "下载: ", "CPU: ", "内存: "].map(String::from));
                    }
                    Field::Bold | Field::Italic | Field::Underline | Field::Strike => {
                        let mask = match field {
                            Field::Bold => 1,
                            Field::Italic => 2,
                            Field::Underline => 4,
                            _ => 8,
                        };
                        let style = if skin {
                            self.skin.font.as_mut().map(|font| &mut font.style)
                        } else {
                            Some(&mut self.appearance.font.style)
                        };
                        if let Some(style) = style {
                            if value {
                                *style |= mask;
                            } else {
                                *style &= !mask;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Message::Number(field, value) => {
                let (min, max) = range(field);
                if let Some(value) = value.filter(|v| v.fract() == 0.0 && (min..=max).contains(v)) {
                    self.invalid.remove(&field);
                    // Range checked before each integer conversion.
                    match field {
                        Field::Points => {
                            if skin {
                                if let Some(font) = &mut self.skin.font {
                                    font.points = value as i32;
                                }
                            } else {
                                self.appearance.font.points = value as u16;
                            }
                        }
                        Field::NetworkMax => self.appearance.graph.network_max = value as u16,
                        Field::Digits => self.appearance.layout.digits = value as u8,
                        Field::ItemSpace => self.appearance.layout.item_space = value as u8,
                        Field::Margin => self.appearance.layout.vertical_margin = value as i8,
                        Field::Left => self.appearance.layout.offset_left = value as i8,
                        Field::Top => self.appearance.layout.offset_top = value as i8,
                        _ => {}
                    }
                } else {
                    self.invalid.insert(field);
                }
            }
            Message::Select(field, Some(index)) => match field {
                Field::Speed => {
                    self.appearance.format.speed = index
                        .checked_sub(1)
                        .and_then(|i| SpeedUnit::ALL.get(i).copied());
                }
                Field::Memory => {
                    self.appearance.format.memory = [
                        MemoryFormat::Inherit,
                        MemoryFormat::Percent,
                        MemoryFormat::Used,
                        MemoryFormat::Available,
                    ][index.min(3)];
                }
                Field::Preset => {
                    self.appearance.selected_preset =
                        u8::try_from(index.min(3)).expect("preset index");
                }
                Field::DarkPreset => {
                    self.appearance.dark_preset = u8::try_from(index.min(3)).expect("preset index");
                }
                Field::LightPreset => {
                    self.appearance.light_preset =
                        u8::try_from(index.min(3)).expect("preset index");
                }
                _ => {}
            },
            Message::Color(field, color) => {
                let color =
                    u32::from(color.r) | (u32::from(color.g) << 8) | (u32::from(color.b) << 16);
                match field {
                    Field::Item(i, j) => {
                        if skin {
                            if let Some(colors) = &mut self.skin.colors {
                                colors[i] = color;
                            }
                        } else {
                            self.appearance.colors.items[i][j] = color;
                        }
                    }
                    Field::Background => self.appearance.colors.background = color,
                    Field::Transparent => self.appearance.colors.transparent = color,
                    Field::GraphColor => self.appearance.colors.graph = color,
                    _ => {}
                }
            }
            Message::Pick(field) => {
                self.selected_color = if self.selected_color == Some(field) {
                    None
                } else {
                    Some(field)
                }
            }
            Message::ApplyPreset => {
                if let Err(error) = self
                    .appearance
                    .apply_preset(usize::from(self.appearance.selected_preset))
                {
                    self.status = error.to_string();
                    self.error = true;
                }
            }
            Message::StorePreset => {
                self.appearance.presets[usize::from(self.appearance.selected_preset)] =
                    self.appearance.colors.clone();
            }
            Message::Reset => {
                self.skin = SkinSettings::default();
                self.theme = SkinThemeSettings::default();
                self.appearance = Appearance::default();
                self.invalid.clear();
                self.selected_color = None;
            }
            Message::Save if self.loaded && self.invalid.is_empty() && self.pending.is_none() => {
                self.pending = Some(request(
                    input,
                    if skin {
                        Command::Skin(self.skin.clone(), self.theme.clone())
                    } else {
                        Command::Appearance(Box::new(self.appearance.clone()))
                    },
                ));
            }
            _ => {}
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "the full appearance editor retains all labels, presets, format and layout controls"
    )]
    pub fn view(
        &self,
        feature: Feature,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        let mut rows = vec![
            info(&self.status, self.error),
            info(
                if self.invalid.is_empty() {
                    ""
                } else {
                    tr("请输入有效的整数。")
                },
                true,
            ),
        ];
        let text = |title, field, value: &str| {
            TextBox::new()
                .header(tr(title))
                .text(value)
                .automation_id(format!("appearance-{field:?}"))
                .on_text_changed(context.callback(move |value: std::rc::Rc<str>| {
                    super::Message::Appearance(Message::Text(field, value.to_string()))
                }))
                .into()
        };
        let check = |title, field, value| toggle(context, title, field, value);
        let number = |title, field, value| number(context, title, field, value);
        let choose = |title, field, values: &[&'static str], index| {
            ComboBox::new()
                .header(tr(title))
                .items_source(values.iter().map(|s| tr(s)))
                .selected_index(index)
                .on_selection_changed(
                    context
                        .callback(move |v| super::Message::Appearance(Message::Select(field, v))),
                )
                .into()
        };
        if feature == Feature::Skin {
            rows.push(forms::section(
                "皮肤与布局",
                vec![
                    text(
                        "皮肤目录（留空使用默认外观）",
                        Field::Directory,
                        &display_path(self.skin.directory.as_deref()),
                    ),
                    check("显示更多信息（大布局）", Field::Large, self.skin.large),
                    check("跟随系统深浅主题", Field::AutoTheme, self.theme.auto_adapt),
                    text(
                        "深色主题皮肤目录",
                        Field::DarkDirectory,
                        &display_path(self.theme.dark_directory.as_deref()),
                    ),
                    text(
                        "浅色主题皮肤目录",
                        Field::LightDirectory,
                        &display_path(self.theme.light_directory.as_deref()),
                    ),
                ],
            ));
            let mut overrides = vec![check(
                "覆盖字体",
                Field::FontOverride,
                self.skin.font.is_some(),
            )];
            if let Some(font) = &self.skin.font {
                overrides.push(text("字体", Field::Font, &font.name));
                overrides.push(number("字号（pt）", Field::Points, f64::from(font.points)));
                overrides.extend(styles(context, font.style));
            }
            overrides.push(check(
                "覆盖标签",
                Field::LabelsOverride,
                self.skin.labels.is_some(),
            ));
            if let Some(labels) = &self.skin.labels {
                for (i, title) in ["上传", "下载", "CPU", "内存"].iter().enumerate() {
                    overrides.push(text(title, Field::Label(i), &labels[i]));
                }
            }
            overrides.push(check(
                "覆盖颜色",
                Field::ColorsOverride,
                self.skin.colors.is_some(),
            ));
            if let Some(colors) = self.skin.colors {
                for (i, title) in ["上传", "下载", "CPU", "内存"].iter().enumerate() {
                    overrides.push(self.color_button(context, title, Field::Item(i, 0), colors[i]));
                }
            }
            rows.push(forms::section("自定义覆盖", overrides));
        } else {
            let a = &self.appearance;
            let theme = traffic_monitor_rs::taskbar_appearance::ThemeState::read();
            let palette = a.resolved_colors(theme);
            let preview = a.content(
                snapshot.display.content(snapshot.base.as_deref()),
                snapshot.base.as_deref(),
                0,
                theme,
            );
            rows.push(forms::section(
                "外观预览",
                vec![
                    Border::new()
                        .padding(Thickness::uniform(16.0))
                        .background(color(palette.background))
                        .content(
                            StackPanel::new().spacing(8.0).children(
                                preview
                                    .items()
                                    .iter()
                                    .map(|value| {
                                        let index = if palette.per_item {
                                            MonitorItem::ALL
                                                .iter()
                                                .position(|item| *item == value.item)
                                                .unwrap_or(0)
                                        } else {
                                            0
                                        };
                                        StackPanel::new()
                                            .orientation(Orientation::Horizontal)
                                            .spacing(8.0)
                                            .children((
                                                TextBlock::new()
                                                    .text(&value.label)
                                                    .font_family(&a.font.face)
                                                    .font_size(
                                                        f64::from(a.font.points) * 96.0 / 72.0,
                                                    )
                                                    .foreground(color(palette.items[index][0])),
                                                TextBlock::new()
                                                    .text(&value.value)
                                                    .font_family(&a.font.face)
                                                    .font_size(
                                                        f64::from(a.font.points) * 96.0 / 72.0,
                                                    )
                                                    .foreground(color(palette.items[index][1])),
                                            ))
                                            .into()
                                    })
                                    .collect::<Vec<_>>(),
                            ),
                        )
                        .into(),
                ],
            ));
            let mut font = vec![
                text("字体", Field::Font, &a.font.face),
                number("字号（pt）", Field::Points, f64::from(a.font.points)),
            ];
            font.extend(styles(context, a.font.style));
            rows.push(forms::section("文字", font));
            rows.push(forms::section(
                "格式",
                vec![
                    choose(
                        "速度单位",
                        Field::Speed,
                        &[
                            "跟随显示设置",
                            "自动字节",
                            "KiB/s",
                            "MiB/s",
                            "自动比特（1024）",
                            "Kib/s",
                            "Mib/s",
                            "自动比特（1000）",
                        ],
                        a.format
                            .speed
                            .and_then(|unit| SpeedUnit::ALL.iter().position(|v| *v == unit))
                            .map_or(0, |i| i + 1),
                    ),
                    choose(
                        "内存格式",
                        Field::Memory,
                        &["跟随显示设置", "百分比", "已用内存", "可用内存"],
                        [
                            MemoryFormat::Inherit,
                            MemoryFormat::Percent,
                            MemoryFormat::Used,
                            MemoryFormat::Available,
                        ]
                        .iter()
                        .position(|v| *v == a.format.memory)
                        .unwrap_or(0),
                    ),
                    check("简短数值", Field::Short, a.format.short),
                    check("隐藏固定速度单位", Field::HideUnit, a.format.hide_unit),
                    check("隐藏百分号", Field::HidePercent, a.format.hide_percent),
                    check("数值与单位间空格", Field::Space, a.format.space),
                ],
            ));
            rows.push(forms::section(
                "布局",
                vec![
                    check("水平排列", Field::Horizontal, a.layout.horizontal),
                    check("右对齐", Field::RightAlign, a.layout.right_align),
                    number("数值预留位数", Field::Digits, f64::from(a.layout.digits)),
                    number("项目间距", Field::ItemSpace, f64::from(a.layout.item_space)),
                    number(
                        "垂直边距",
                        Field::Margin,
                        f64::from(a.layout.vertical_margin),
                    ),
                    number("水平偏移", Field::Left, f64::from(a.layout.offset_left)),
                    number("垂直偏移", Field::Top, f64::from(a.layout.offset_top)),
                ],
            ));
            let mut colors = vec![
                check("各项目使用独立颜色", Field::PerItem, a.colors.per_item),
                self.color_button(context, "背景色", Field::Background, a.colors.background),
                self.color_button(context, "透明色", Field::Transparent, a.colors.transparent),
                self.color_button(context, "图表色", Field::GraphColor, a.colors.graph),
            ];
            for (index, item) in MonitorItem::ALL.iter().enumerate() {
                colors.push(
                    Expander::new()
                        .header(tr(item.label()))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .content(StackPanel::new().spacing(12.0).children((
                            text(
                                "显示标签（留空使用默认标签）",
                                Field::Label(index),
                                a.items[index].label.as_deref().unwrap_or(""),
                            ),
                            self.color_button(
                                context,
                                "标签颜色",
                                Field::Item(index, 0),
                                a.colors.items[index][0],
                            ),
                            self.color_button(
                                context,
                                "数值颜色",
                                Field::Item(index, 1),
                                a.colors.items[index][1],
                            ),
                        )))
                        .into(),
                );
            }
            rows.push(forms::section("标签与颜色", colors));
            rows.push(forms::section(
                "颜色预设",
                vec![
                    choose(
                        "当前预设",
                        Field::Preset,
                        &["1", "2", "3", "4"],
                        usize::from(a.selected_preset),
                    ),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((
                            Button::new().content(tr("载入预设")).on_click(
                                context.message(super::Message::Appearance(Message::ApplyPreset)),
                            ),
                            Button::new().content(tr("保存至预设")).on_click(
                                context.message(super::Message::Appearance(Message::StorePreset)),
                            ),
                        ))
                        .into(),
                    check(
                        "自动保存至当前主题预设",
                        Field::AutoSave,
                        a.auto_save_preset,
                    ),
                    check("跟随系统深浅主题", Field::Follow, a.follow_system),
                    choose(
                        "深色主题预设",
                        Field::DarkPreset,
                        &["1", "2", "3", "4"],
                        usize::from(a.dark_preset),
                    ),
                    choose(
                        "浅色主题预设",
                        Field::LightPreset,
                        &["1", "2", "3", "4"],
                        usize::from(a.light_preset),
                    ),
                    check("图表色跟随系统", Field::GraphFollow, a.graph_follow_system),
                ],
            ));
            rows.push(forms::section(
                "图表",
                vec![
                    check("显示占用图表", Field::Utilization, a.graph.utilization),
                    check("显示网速图表", Field::Network, a.graph.network),
                    check("滚动图表", Field::Scrolling, a.graph.scrolling),
                    check("虚线边框", Field::Dashed, a.graph.dashed_box),
                    number(
                        "网速图表上限",
                        Field::NetworkMax,
                        f64::from(a.graph.network_max),
                    ),
                    check("上限使用 MiB/s", Field::NetworkMib, a.graph.network_mib),
                ],
            ));
        }
        StackPanel::new().spacing(20.0).children(rows).into()
    }
    fn color_button(
        &self,
        context: &ViewContext<DialogWindow>,
        title: &'static str,
        field: Field,
        value: u32,
    ) -> View {
        let mut rows = vec![
            Button::new()
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((
                            Border::new()
                                .width(20.0)
                                .height(20.0)
                                .background(color(value)),
                            TextBlock::new().text(tr(title)),
                        )),
                )
                .on_click(context.message(super::Message::Appearance(Message::Pick(field))))
                .into(),
        ];
        if self.selected_color == Some(field) {
            rows.push(
                ColorPicker::new()
                    .color(color(value))
                    .on_color_changed(context.callback(move |value| {
                        super::Message::Appearance(Message::Color(field, value))
                    }))
                    .into(),
            );
        }
        StackPanel::new().spacing(8.0).children(rows).into()
    }
    pub fn actions(&self, context: &ViewContext<DialogWindow>) -> View {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                Button::new()
                    .content(tr("应用并保存"))
                    .style(ButtonStyle::Accent)
                    .automation_id("dialog-apply")
                    .is_enabled(self.loaded && self.invalid.is_empty() && self.pending.is_none())
                    .on_click(context.message(super::Message::Appearance(Message::Save))),
                Button::new()
                    .content(tr("恢复默认草稿"))
                    .on_click(context.message(super::Message::Appearance(Message::Reset))),
            ))
            .into()
    }
}
fn path(value: &str) -> Option<PathBuf> {
    (!value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
}
fn display_path(value: Option<&std::path::Path>) -> String {
    value.map_or_else(String::new, |p| p.to_string_lossy().into_owned())
}
fn color(value: u32) -> Color {
    let [r, g, b, _] = value.to_le_bytes();
    Color::rgb(r, g, b)
}
fn range(field: Field) -> (f64, f64) {
    match field {
        Field::Points => (1.0, 200.0),
        Field::Digits => (3.0, 7.0),
        Field::ItemSpace => (0.0, 32.0),
        Field::Margin => (-10.0, 10.0),
        Field::Left | Field::Top => (-32.0, 32.0),
        _ => (1.0, 1024.0),
    }
}
fn toggle(
    context: &ViewContext<DialogWindow>,
    title: &'static str,
    field: Field,
    value: bool,
) -> View {
    ToggleSwitch::new()
        .header(tr(title))
        .is_on(value)
        .on_content(tr("开"))
        .off_content(tr("关"))
        .on_toggled(
            context.callback(move |v| super::Message::Appearance(Message::Toggle(field, v))),
        )
        .into()
}
fn number(
    context: &ViewContext<DialogWindow>,
    title: &'static str,
    field: Field,
    value: f64,
) -> View {
    let (min, max) = range(field);
    NumberBox::new()
        .header(tr(title))
        .value(value)
        .minimum(min)
        .maximum(max)
        .spin_button_placement_mode(NumberBoxSpinButtonPlacementMode::Inline)
        .on_value_changed(
            context.callback(move |v| super::Message::Appearance(Message::Number(field, v))),
        )
        .into()
}
fn styles(context: &ViewContext<DialogWindow>, value: u8) -> Vec<View> {
    [
        ("粗体", Field::Bold, 1),
        ("斜体", Field::Italic, 2),
        ("下划线", Field::Underline, 4),
        ("删除线", Field::Strike, 8),
    ]
    .into_iter()
    .map(|(title, field, mask)| toggle(context, title, field, value & mask != 0))
    .collect()
}
