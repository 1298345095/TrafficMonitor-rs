//! Draft-only skin and taskbar editors. The desktop remains the runtime owner.
use super::{
    Border, Button, ButtonStyle, Color, ColorPicker, ComboBox, Command, DialogInput, DialogWindow,
    Expander, Feature, HorizontalAlignment, NumberBox, NumberBoxSpinButtonPlacementMode,
    Orientation, StackPanel, TextBlock, TextBox, Thickness, View, ViewContext, forms, info, mpsc,
    request, tr,
};
use std::{collections::BTreeSet, path::PathBuf};
use traffic_monitor_rs::{
    display_settings::MonitorItem,
    file_pickers,
    skins::{
        LegacySkin, SKIN_ITEMS, SkinFont, SkinSettings, SkinSettingsStore, SkinThemeSettings,
        SkinThemeStore,
    },
    taskbar_appearance::{Appearance, AppearanceStore, MemoryFormat, SpeedUnit},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Directory,
    SavedSkin,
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
    TransparentBackground,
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
    PresetDestination,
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
    ApplyPreset(usize),
    StorePreset,
    Reset,
    Save,
    ReadSkin,
    Browse(Field),
    Picked(Field, Result<Option<PathBuf>, String>),
}
struct LoadedSkin {
    settings: SkinSettings,
    model: Option<Box<LegacySkin>>,
}
pub struct Editor {
    skin: SkinSettings,
    bundled_skins: Vec<PathBuf>,
    directory: String,
    skin_model: Option<Box<LegacySkin>>,
    skin_items: Vec<MonitorItem>,
    skin_loading: Option<mpsc::Receiver<Result<LoadedSkin, String>>>,
    theme: SkinThemeSettings,
    appearance: Appearance,
    preset_destination: usize,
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
            bundled_skins: if feature == Feature::Skin {
                traffic_monitor_rs::skins::bundled_skins().unwrap_or_default()
            } else {
                Vec::new()
            },
            directory: String::new(),
            skin_model: None,
            skin_items: SKIN_ITEMS.to_vec(),
            skin_loading: None,
            theme: SkinThemeSettings::default(),
            appearance: Appearance::default(),
            preset_destination: 3,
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
        value.directory = display_path(value.skin.directory.as_deref());
        value.preset_destination = usize::from(value.appearance.selected_preset);
        if feature == Feature::Skin && value.loaded && value.skin.directory.is_some() {
            value.read_skin();
        }
        value
    }
    pub fn needs_poll(&self) -> bool {
        self.pending.is_some() || self.skin_loading.is_some()
    }
    pub fn poll(&mut self) {
        if let Some(result) = self
            .skin_loading
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            self.skin_loading = None;
            match result {
                Ok(loaded) => {
                    self.skin = loaded.settings;
                    self.directory = display_path(self.skin.directory.as_deref());
                    self.skin_items = loaded
                        .model
                        .as_ref()
                        .map_or_else(|| SKIN_ITEMS.to_vec(), |model| model.monitor_items());
                    self.skin_model = loaded.model;
                    self.selected_color = None;
                    self.invalid.clear();
                    self.error = false;
                    self.status =
                        tr("ui.skin_loaded_each_skin_retains_its_appearance_draft_choose_apply_and_save_to_use_it").into();
                }
                Err(error) => {
                    self.error = true;
                    self.status = error;
                }
            }
        }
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
    fn read_skin(&mut self) {
        let directory = path(&self.directory);
        let mut settings = self.skin.clone();
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("skin-preview".into())
            .spawn(move || {
                let result = (|| {
                    let model = directory
                        .as_deref()
                        .map(LegacySkin::read)
                        .transpose()
                        .map_err(|error| error.to_string())?
                        .map(Box::new);
                    let directory = model.as_ref().map(|model| model.directory.clone());
                    settings
                        .select_directory(directory)
                        .map_err(|error| error.to_string())?;
                    settings.validate().map_err(|error| error.to_string())?;
                    Ok(LoadedSkin { settings, model })
                })();
                let _ = sender.send(result);
            }) {
            Ok(_) => {
                self.skin_loading = Some(receiver);
                self.error = false;
                self.status = tr("ui.loading_skin").into();
            }
            Err(error) => {
                self.error = true;
                self.status = error.to_string();
            }
        }
    }

    fn load_preset(&mut self, index: usize) {
        match self.appearance.apply_preset(index) {
            Ok(()) => {
                self.preset_destination = index;
                self.selected_color = None;
                self.error = false;
                self.status = traffic_monitor_rs::localization::format(
                    "ui.preset_loaded",
                    &[&(index + 1).to_string()],
                );
            }
            Err(error) => {
                self.status = error.to_string();
                self.error = true;
            }
        }
    }

    fn store_preset(&mut self) {
        self.appearance.presets[self.preset_destination] = self.appearance.colors.clone();
    }

    fn active_preset(
        &self,
        theme: traffic_monitor_rs::taskbar_appearance::ThemeState,
    ) -> Option<usize> {
        let actual = self.appearance.resolved_colors(theme);
        let matches = |preset: &traffic_monitor_rs::taskbar_appearance::Colors| {
            let mut preset = preset.clone();
            if self.appearance.graph_follow_system {
                preset.graph = actual.graph;
            }
            preset == actual
        };
        let preferred = usize::from(if self.appearance.follow_system {
            if theme.light {
                self.appearance.light_preset
            } else {
                self.appearance.dark_preset
            }
        } else {
            self.appearance.selected_preset
        });
        if self.appearance.presets.get(preferred).is_some_and(matches) {
            Some(preferred)
        } else {
            self.appearance.presets.iter().position(matches)
        }
    }

    fn saved_skins(&self) -> Vec<Option<PathBuf>> {
        let mut directories: Vec<_> = self
            .skin
            .profiles
            .values()
            .map(|profile| profile.directory.clone())
            .collect();
        directories.push(None);
        directories.extend(self.bundled_skins.iter().cloned().map(Some));
        directories.push(self.skin.directory.clone());
        directories.sort();
        directories.dedup();
        directories
    }

    fn skin_label(&self, item: MonitorItem) -> String {
        self.skin.label_override(item).map_or_else(
            || {
                self.skin_model.as_ref().map_or_else(
                    || format!("{}: ", item.label()),
                    |model| model.default_label(item),
                )
            },
            str::to_owned,
        )
    }

    fn skin_color(&self, item: MonitorItem) -> u32 {
        self.skin.color_override(item).unwrap_or_else(|| {
            self.skin_model
                .as_ref()
                .map_or(0, |model| model.default_color(item))
        })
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
    pub fn update(
        &mut self,
        message: Message,
        input: &DialogInput,
        context: &windows_reactor::ComponentContext<DialogWindow>,
    ) {
        let skin = input.feature == Feature::Skin;
        match message {
            Message::Browse(field) if self.pending.is_none() && self.skin_loading.is_none() => {
                if !file_pickers::skin().request(context, move |result| {
                    super::Message::Appearance(Message::Picked(
                        field,
                        result.map_err(|error| error.to_string()),
                    ))
                }) {
                    self.error = true;
                    self.status = tr("ui.the_window_is_not_ready_yet_try_again_shortly").into();
                }
            }
            Message::Picked(field, result)
                if self.pending.is_none() && self.skin_loading.is_none() =>
            {
                match result {
                    Ok(Some(path)) => self.update(
                        Message::Text(field, display_path(Some(&path))),
                        input,
                        context,
                    ),
                    Ok(None) => {}
                    Err(error) => {
                        self.error = true;
                        self.status = error;
                    }
                }
            }
            Message::Text(field, value) => match field {
                Field::Directory => {
                    self.directory = value;
                    self.skin_loading = None;
                }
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
                        if let Some(item) = MonitorItem::ALL.get(index) {
                            self.skin.set_label_override(*item, value);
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
                    Field::TransparentBackground => {
                        self.appearance.colors.set_background_transparent(value);
                    }
                    Field::FontOverride => {
                        self.skin.font = value.then(|| {
                            self.skin_model.as_ref().map_or_else(
                                || SkinFont {
                                    name: "Segoe UI".into(),
                                    points: 10,
                                    style: 0,
                                },
                                |model| model.font.clone(),
                            )
                        });
                    }
                    Field::ColorsOverride => {
                        if value {
                            for item in self.skin_items.clone() {
                                self.skin.set_color_override(item, self.skin_color(item));
                            }
                        } else {
                            self.skin.clear_colors();
                        }
                    }
                    Field::LabelsOverride => {
                        if value {
                            for item in self.skin_items.clone() {
                                self.skin.set_label_override(item, self.skin_label(item));
                            }
                        } else {
                            self.skin.clear_labels();
                        }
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
                Field::SavedSkin => {
                    if let Some(directory) = self.saved_skins().get(index) {
                        self.directory = display_path(directory.as_deref());
                        self.read_skin();
                    }
                }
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
                Field::PresetDestination => {
                    self.preset_destination = index.min(3);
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
                            if let Some(item) = MonitorItem::ALL.get(i) {
                                self.skin.set_color_override(*item, color);
                            }
                        } else {
                            self.appearance.colors.items[i][j] = color;
                        }
                    }
                    Field::Background => self.appearance.colors.set_background(color),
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
            Message::ApplyPreset(index) => self.load_preset(index),
            Message::StorePreset => self.store_preset(),
            Message::Reset => {
                if let Err(error) = self.skin.select_directory(None) {
                    self.error = true;
                    self.status = error.to_string();
                    return;
                }
                self.skin.font = None;
                self.skin.large = false;
                self.skin.clear_colors();
                self.skin.clear_labels();
                self.directory.clear();
                self.skin_model = None;
                self.skin_items = SKIN_ITEMS.to_vec();
                self.skin_loading = None;
                self.theme = SkinThemeSettings::default();
                self.appearance = Appearance::default();
                self.preset_destination = usize::from(self.appearance.selected_preset);
                self.invalid.clear();
                self.selected_color = None;
            }
            Message::ReadSkin if self.pending.is_none() => self.read_skin(),
            Message::Save
                if self.loaded
                    && self.invalid.is_empty()
                    && self.pending.is_none()
                    && self.skin_loading.is_none()
                    && (!skin
                        || self.directory == display_path(self.skin.directory.as_deref())) =>
            {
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
                    tr("ui.enter_a_valid_integer")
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
        let browse = |field| {
            Button::new()
                .content(tr("ui.browse_path"))
                .automation_id(format!("skin-browse-{field:?}"))
                .vertical_alignment(windows_reactor::VerticalAlignment::Bottom)
                .is_enabled(self.pending.is_none() && self.skin_loading.is_none())
                .on_click(context.message(super::Message::Appearance(Message::Browse(field))))
        };
        let directory = |title, field, value: &str| -> View {
            windows_reactor::Grid::new()
                .columns([
                    windows_reactor::GridLength::STAR,
                    windows_reactor::GridLength::Auto,
                ])
                .column_spacing(12.0)
                .children((text(title, field, value), browse(field).grid_column(1)))
                .into()
        };
        let number = |title, field, value| number(context, title, field, value);
        let choose = |title, field, values: &[&'static str], index| {
            ComboBox::new()
                .automation_id(format!("appearance-{field:?}"))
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
                "ui.skins_and_layout",
                vec![
                    windows_reactor::Grid::new()
                        .columns([
                            windows_reactor::GridLength::STAR,
                            windows_reactor::GridLength::Auto,
                            windows_reactor::GridLength::Auto,
                        ])
                        .column_spacing(12.0)
                        .children((
                            text(
                                "ui.skin_folder_leave_blank_for_the_default",
                                Field::Directory,
                                &self.directory,
                            ),
                            browse(Field::Directory).grid_column(1),
                            Button::new()
                                .grid_column(2)
                                .vertical_alignment(windows_reactor::VerticalAlignment::Bottom)
                                .content(tr("ui.load_skin"))
                                .automation_id("skin-read")
                                .is_enabled(self.pending.is_none() && self.skin_loading.is_none())
                                .on_click(
                                    context.message(super::Message::Appearance(Message::ReadSkin)),
                                ),
                        ))
                        .into(),
                    ComboBox::new()
                        .header(tr("ui.switch_skin"))
                        .automation_id("skin-saved")
                        .items_source(
                            self.saved_skins()
                                .iter()
                                .map(|directory| {
                                    directory.as_deref().map_or_else(
                                        || tr("ui.default_appearance").to_owned(),
                                        |directory| {
                                            if self.bundled_skins.iter().any(|skin| skin == directory) {
                                                directory.file_name().unwrap_or_default().to_string_lossy().into_owned()
                                            } else {
                                                display_path(Some(directory))
                                            }
                                        },
                                    )
                                })
                                .collect::<Vec<_>>(),
                        )
                        .selected_index(
                            self.saved_skins()
                                .iter()
                                .position(|directory| *directory == self.skin.directory),
                        )
                        .is_enabled(self.skin_loading.is_none() && self.pending.is_none())
                        .on_selection_changed(context.callback(|index| {
                            super::Message::Appearance(Message::Select(Field::SavedSkin, index))
                        }))
                        .into(),
                    super::super::caption(tr(
                        "ui.enter_a_folder_and_load_the_skin_to_edit_its_appearance_saved_settings_change_only_after",
                    ))
                    .into(),
                    check("ui.show_more_information_large_layout", Field::Large, self.skin.large),
                    check("ui.follow_system_light_dark_theme", Field::AutoTheme, self.theme.auto_adapt),
                    directory(
                        "ui.dark_theme_skin_folder",
                        Field::DarkDirectory,
                        &display_path(self.theme.dark_directory.as_deref()),
                    ),
                    directory(
                        "ui.light_theme_skin_folder",
                        Field::LightDirectory,
                        &display_path(self.theme.light_directory.as_deref()),
                    ),
                ],
            ));
            let mut overrides = vec![check(
                "ui.override_font",
                Field::FontOverride,
                self.skin.font.is_some(),
            )];
            if let Some(font) = &self.skin.font {
                overrides.push(text("ui.font", Field::Font, &font.name));
                overrides.push(number(
                    "ui.font_size_pt",
                    Field::Points,
                    f64::from(font.points),
                ));
                overrides.extend(styles(context, font.style));
            }
            let labels = self.skin.has_label_overrides();
            let colors = self.skin.has_color_overrides();
            overrides.push(
                windows_reactor::Grid::new()
                    .columns([windows_reactor::GridLength::STAR; 2])
                    .column_spacing(12.0)
                    .children((
                        check("ui.override_labels", Field::LabelsOverride, labels),
                        Border::new().grid_column(1).content(check(
                            "ui.override_colors",
                            Field::ColorsOverride,
                            colors,
                        )),
                    ))
                    .into(),
            );
            if labels || colors {
                for item in &self.skin_items {
                    let i = MonitorItem::ALL
                        .iter()
                        .position(|value| value == item)
                        .expect("known skin metric");
                    let label = if labels {
                        text(item.label(), Field::Label(i), &self.skin_label(*item))
                    } else {
                        TextBlock::new().text(item.label()).into()
                    };
                    let color = if colors {
                        self.color_button(
                            context,
                            "ui.color",
                            Field::Item(i, 0),
                            self.skin_color(*item),
                        )
                    } else {
                        View::from("")
                    };
                    overrides.push(
                        windows_reactor::Grid::new()
                            .columns([
                                windows_reactor::GridLength::STAR,
                                windows_reactor::GridLength::Auto,
                            ])
                            .column_spacing(12.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(windows_reactor::VerticalAlignment::Top)
                                    .content(label),
                                Border::new()
                                    .grid_column(1)
                                    .vertical_alignment(windows_reactor::VerticalAlignment::Bottom)
                                    .content(color),
                            ))
                            .into(),
                    );
                }
            }
            rows.push(forms::section("ui.custom_overrides", overrides));
        } else {
            let a = &self.appearance;
            let theme = traffic_monitor_rs::taskbar_appearance::ThemeState::read();
            let palette = a.resolved_colors(theme);
            let active_preset = self.active_preset(theme);
            let preview = a.content(
                snapshot.display.content(snapshot.base.as_deref()),
                snapshot.base.as_deref(),
                0,
                theme,
            );
            rows.push(forms::section(
                "ui.color_presets",
                vec![
                    windows_reactor::Grid::new()
                        .columns([windows_reactor::GridLength::STAR; 2])
                        .rows([windows_reactor::GridLength::Auto; 2])
                        .column_spacing(8.0)
                        .row_spacing(8.0)
                        .children(
                            [
                                "ui.preset_1_dark",
                                "ui.preset_2_dark_colors",
                                "ui.preset_3_light_colors",
                                "ui.preset_4_light",
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(index, label)| {
                                let button = Button::new()
                                    .automation_id(format!("appearance-load-preset-{index}"))
                                    .content(tr(label))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .is_enabled(self.pending.is_none())
                                    .grid_row(i32::try_from(index / 2).expect("two preset rows"))
                                    .grid_column(
                                        i32::try_from(index % 2).expect("two preset columns"),
                                    )
                                    .on_click(context.message(super::Message::Appearance(
                                        Message::ApplyPreset(index),
                                    )));
                                if active_preset == Some(index) {
                                    button.style(ButtonStyle::Accent).into()
                                } else {
                                    button.into()
                                }
                            })
                            .collect::<Vec<View>>(),
                        )
                        .into(),
                    super::super::caption(tr("ui.preset_loaded_apply_to_use")).into(),
                ],
            ));
            rows.push(forms::section(
                "ui.appearance_preview",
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
                text("ui.font", Field::Font, &a.font.face),
                number("ui.font_size_pt", Field::Points, f64::from(a.font.points)),
            ];
            font.extend(styles(context, a.font.style));
            rows.push(forms::section("ui.text", font));
            rows.push(forms::section(
                "ui.formatting",
                vec![
                    choose(
                        "ui.speed_unit",
                        Field::Speed,
                        &[
                            "ui.use_display_settings",
                            "ui.automatic_bytes",
                            "KiB/s",
                            "MiB/s",
                            "ui.automatic_bits_1024",
                            "Kib/s",
                            "Mib/s",
                            "ui.automatic_bits_1000",
                        ],
                        a.format
                            .speed
                            .and_then(|unit| SpeedUnit::ALL.iter().position(|v| *v == unit))
                            .map_or(0, |i| i + 1),
                    ),
                    choose(
                        "ui.memory_format",
                        Field::Memory,
                        &[
                            "ui.use_display_settings",
                            "ui.percentage",
                            "ui.used_memory",
                            "ui.available_memory",
                        ],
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
                    check("ui.compact_values", Field::Short, a.format.short),
                    check(
                        "ui.hide_fixed_speed_units",
                        Field::HideUnit,
                        a.format.hide_unit,
                    ),
                    check(
                        "ui.hide_percent_sign",
                        Field::HidePercent,
                        a.format.hide_percent,
                    ),
                    check("ui.space_before_units", Field::Space, a.format.space),
                ],
            ));
            rows.push(forms::section(
                "ui.layout",
                vec![
                    check(
                        "ui.horizontal_arrange",
                        Field::Horizontal,
                        a.layout.horizontal,
                    ),
                    check("ui.align_right", Field::RightAlign, a.layout.right_align),
                    number(
                        "ui.reserved_digits",
                        Field::Digits,
                        f64::from(a.layout.digits),
                    ),
                    number(
                        "ui.item_spacing",
                        Field::ItemSpace,
                        f64::from(a.layout.item_space),
                    ),
                    number(
                        "ui.vertical_margin",
                        Field::Margin,
                        f64::from(a.layout.vertical_margin),
                    ),
                    number(
                        "ui.horizontal_offset",
                        Field::Left,
                        f64::from(a.layout.offset_left),
                    ),
                    number(
                        "ui.vertical_offset",
                        Field::Top,
                        f64::from(a.layout.offset_top),
                    ),
                ],
            ));
            let mut colors = vec![
                check(
                    "ui.taskbar_transparent_background",
                    Field::TransparentBackground,
                    a.colors.is_background_transparent(),
                ),
                check(
                    "ui.use_separate_colors_for_each_item",
                    Field::PerItem,
                    a.colors.per_item,
                ),
                self.color_button(
                    context,
                    "ui.background",
                    Field::Background,
                    a.colors.background,
                ),
                self.color_button(context, "ui.graph_color", Field::GraphColor, a.colors.graph),
            ];
            for (index, item) in MonitorItem::ALL.iter().enumerate() {
                colors.push(
                    Expander::new()
                        .header(tr(item.label()))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .content(StackPanel::new().spacing(12.0).children((
                            text(
                                "ui.display_label_leave_blank_for_the_default",
                                Field::Label(index),
                                a.items[index].label.as_deref().unwrap_or(""),
                            ),
                            self.color_button(
                                context,
                                "ui.label_color",
                                Field::Item(index, 0),
                                a.colors.items[index][0],
                            ),
                            self.color_button(
                                context,
                                "ui.value_color",
                                Field::Item(index, 1),
                                a.colors.items[index][1],
                            ),
                        )))
                        .into(),
                );
            }
            rows.push(forms::section("ui.labels_and_colors", colors));
            rows.push(forms::section(
                "ui.preset_storage_and_theme",
                vec![
                    choose(
                        "ui.save_preset_destination",
                        Field::PresetDestination,
                        &["1", "2", "3", "4"],
                        self.preset_destination,
                    ),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((Button::new().content(tr("ui.save_to_preset")).on_click(
                            context.message(super::Message::Appearance(Message::StorePreset)),
                        ),))
                        .into(),
                    check(
                        "ui.automatically_save_to_the_current_theme_preset",
                        Field::AutoSave,
                        a.auto_save_preset,
                    ),
                    check(
                        "ui.follow_system_light_dark_theme",
                        Field::Follow,
                        a.follow_system,
                    ),
                    choose(
                        "ui.dark_theme_preset",
                        Field::DarkPreset,
                        &["1", "2", "3", "4"],
                        usize::from(a.dark_preset),
                    ),
                    choose(
                        "ui.light_theme_preset",
                        Field::LightPreset,
                        &["1", "2", "3", "4"],
                        usize::from(a.light_preset),
                    ),
                    check(
                        "ui.use_the_system_graph_color",
                        Field::GraphFollow,
                        a.graph_follow_system,
                    ),
                ],
            ));
            rows.push(forms::section(
                "ui.figure",
                vec![
                    check(
                        "ui.show_utilization_graphs",
                        Field::Utilization,
                        a.graph.utilization,
                    ),
                    check("ui.show_network_graphs", Field::Network, a.graph.network),
                    check("ui.scrolling_graphs", Field::Scrolling, a.graph.scrolling),
                    check("ui.dashed_border", Field::Dashed, a.graph.dashed_box),
                    number(
                        "ui.network_graph_limit",
                        Field::NetworkMax,
                        f64::from(a.graph.network_max),
                    ),
                    check(
                        "ui.use_mib_s_for_the_limit",
                        Field::NetworkMib,
                        a.graph.network_mib,
                    ),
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
                .automation_id(format!("appearance-color-{field:?}"))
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
                    .automation_id(format!("appearance-picker-{field:?}"))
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
                    .content(tr("ui.apply_and_save"))
                    .style(ButtonStyle::Accent)
                    .automation_id("dialog-apply")
                    .is_enabled(
                        self.loaded
                            && self.invalid.is_empty()
                            && self.pending.is_none()
                            && self.skin_loading.is_none()
                            && self.directory == display_path(self.skin.directory.as_deref()),
                    )
                    .on_click(context.message(super::Message::Appearance(Message::Save))),
                Button::new()
                    .content(tr("ui.reset_draft_to_defaults"))
                    .automation_id("appearance-reset")
                    .on_click(context.message(super::Message::Appearance(Message::Reset))),
            ))
            .into()
    }
}
fn path(value: &str) -> Option<PathBuf> {
    (!value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
}
fn display_path(value: Option<&std::path::Path>) -> String {
    let value = value.map_or_else(String::new, |path| path.to_string_lossy().into_owned());
    if let Some(path) = value.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{path}")
    } else {
        value.strip_prefix(r"\\?\").unwrap_or(&value).to_owned()
    }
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
    super::super::row(
        title,
        "",
        super::super::compact_toggle()
            .automation_id(format!("appearance-{field:?}"))
            .automation_name(tr(title))
            .is_on(value)
            .on_content(tr("ui.on"))
            .off_content(tr("ui.off"))
            .on_toggled(
                context.callback(move |v| super::Message::Appearance(Message::Toggle(field, v))),
            )
            .into(),
    )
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
        ("ui.bold", Field::Bold, 1),
        ("ui.italic", Field::Italic, 2),
        ("ui.underline", Field::Underline, 4),
        ("ui.strikeout", Field::Strike, 8),
    ]
    .into_iter()
    .map(|(title, field, mask)| toggle(context, title, field, value & mask != 0))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_selector_does_not_highlight_a_preset_other_than_the_visible_palette() {
        use traffic_monitor_rs::taskbar_appearance::ThemeState;
        let snapshot = super::super::super::native_tests::snapshot();
        let mut editor = Editor::new(&snapshot, Feature::Appearance);
        editor.appearance.apply_preset(1).unwrap();
        // Old files use this field for the last selector/storage target, not the loaded palette.
        editor.appearance.selected_preset = 2;
        assert_eq!(editor.active_preset(ThemeState::default()), Some(1));
        editor.appearance.colors.items[0][0] = 0x12_34_56;
        assert_eq!(editor.active_preset(ThemeState::default()), None);
    }

    #[test]
    fn preset_highlight_follows_effective_theme_and_retains_duplicate_slot_identity() {
        use traffic_monitor_rs::taskbar_appearance::ThemeState;
        let snapshot = super::super::super::native_tests::snapshot();
        let mut editor = Editor::new(&snapshot, Feature::Appearance);
        editor.appearance.follow_system = true;
        editor.appearance.dark_preset = 1;
        editor.appearance.light_preset = 2;
        editor.appearance.graph_follow_system = true;
        assert_eq!(
            editor.active_preset(ThemeState {
                light: true,
                accent: 0x12_34_56
            }),
            Some(2)
        );
        assert_eq!(
            editor.active_preset(ThemeState {
                light: false,
                accent: 0x12_34_56
            }),
            Some(1)
        );
        editor.appearance.follow_system = false;
        editor.appearance.graph_follow_system = false;
        editor.appearance.presets[3] = editor.appearance.presets[2].clone();
        editor.load_preset(3);
        assert_eq!(editor.active_preset(ThemeState::default()), Some(3));
    }

    #[test]
    fn direct_preset_load_clears_color_editing_and_storage_target_does_not_load_colors() {
        let snapshot = super::super::super::native_tests::snapshot();
        let mut editor = Editor::new(&snapshot, Feature::Appearance);
        editor.appearance.font.face = "Consolas".into();
        for index in [0, 1, 2, 3, 2, 1, 0, 3] {
            editor.preset_destination = (index + 1) % 4;
            editor.selected_color = Some(Field::Background);
            editor.load_preset(index);
            assert_eq!(
                editor.appearance.colors,
                Appearance::default().presets[index]
            );
            assert_eq!(usize::from(editor.appearance.selected_preset), index);
            assert_eq!(editor.preset_destination, index);
            assert_eq!(editor.selected_color, None);
            assert_eq!(editor.appearance.font.face, "Consolas");
        }
        let current = editor.appearance.colors.clone();
        editor.preset_destination = 0;
        editor.store_preset();
        assert_eq!(editor.appearance.presets[0], current);
        assert_eq!(editor.appearance.colors, current);
        assert_eq!(editor.appearance.selected_preset, 3);
    }
}
