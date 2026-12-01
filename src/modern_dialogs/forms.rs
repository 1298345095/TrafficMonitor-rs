use super::{
    Button, ButtonStyle, ComboBox, Command, DialogInput, DialogWindow, Feature, FontWeight,
    HorizontalAlignment, Host, LanguageSettings, LoginSettings, NotificationSettings, NumberBox,
    NumberBoxSpinButtonPlacementMode, Orientation, ProcessRankingSettings, ShortcutChoice,
    StackPanel, TextBlock, TextBox, ToggleSwitch, View, ViewContext, info, mpsc, request, tr,
};
use std::{collections::BTreeSet, path::PathBuf};
use traffic_monitor_rs::{
    host_shortcuts::ShortcutStore, localization::LanguageStore, notifications::TrafficUnit,
    process_ranking::RankingColorMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Startup,
    Collection,
    Traffic,
    TrafficValue,
    TrafficUnit,
    Memory,
    MemoryValue,
    Language,
    FloatingAction,
    TaskbarAction,
    FloatingProgram,
    TaskbarProgram,
    Names,
    Area,
    AreaWidth,
    Popup,
    NativeTooltip,
    TaskbarTooltip,
    FloatingTooltip,
    Color,
}
#[derive(Clone)]
pub enum Message {
    Toggle(Field, bool),
    Number(Field, Option<f64>),
    Select(Field, Option<usize>),
    Text(Field, String),
    Save,
    Shortcut(Host),
}

enum Draft {
    Login(LoginSettings),
    Shortcuts([ShortcutChoice; 2]),
    Language(LanguageSettings),
    Notifications(NotificationSettings),
    Ranking(ProcessRankingSettings),
    Invalid,
}
pub struct Form {
    draft: Draft,
    languages: Vec<LanguageSettings>,
    invalid: BTreeSet<Field>,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    status: String,
    error: bool,
}

impl Form {
    pub fn new(feature: Feature, snapshot: &super::super::Snapshot) -> Self {
        let root = snapshot.root.as_deref();
        let loaded: Result<Draft, String> = (|| {
            Ok(match feature {
                Feature::Login => Draft::Login(
                    root.map(LoginSettings::load)
                        .transpose()?
                        .unwrap_or_default(),
                ),
                Feature::Shortcuts => Draft::Shortcuts(if let Some(root) = root {
                    let store = ShortcutStore::new(root);
                    [store.load(Host::Floating)?, store.load(Host::Taskbar)?]
                } else {
                    Default::default()
                }),
                Feature::Language => Draft::Language(
                    root.map(|root| LanguageStore::new(root).load())
                        .transpose()?
                        .unwrap_or_default(),
                ),
                Feature::Notifications => Draft::Notifications(
                    root.map(NotificationSettings::load)
                        .transpose()?
                        .unwrap_or_default(),
                ),
                Feature::RankingOptions => Draft::Ranking(
                    root.map(ProcessRankingSettings::load)
                        .transpose()?
                        .unwrap_or_default(),
                ),
                _ => Draft::Invalid,
            })
        })()
        .map_err(|error: std::io::Error| error.to_string());
        let mut languages = vec![
            LanguageSettings::default(),
            LanguageSettings::for_language("zh-CN").expect("built-in language"),
            LanguageSettings::for_language("en-US").expect("built-in language"),
        ];
        let (draft, mut status, error) = match loaded {
            Ok(draft) => (draft, String::new(), false),
            Err(error) => (Draft::Invalid, error, true),
        };
        if snapshot.root.is_some() {
            if let Draft::Login(settings) = &draft {
                status = std::env::current_exe()
                    .and_then(|executable| {
                        traffic_monitor_rs::login::LoginStartup::default()
                            .status(*settings, &executable)
                    })
                    .map_or_else(
                        |error| error.to_string(),
                        |status| status.description().to_owned(),
                    );
            }
        }
        if let Draft::Language(choice) = &draft {
            if !languages.contains(choice) {
                languages.push(choice.clone());
            }
        }
        Self {
            draft,
            languages,
            invalid: BTreeSet::new(),
            pending: None,
            status,
            error,
        }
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
        reason = "typed field dispatch keeps each form draft and its save command together"
    )]
    pub fn update(&mut self, message: Message, input: &DialogInput) {
        match message {
            Message::Toggle(field, value) => match &mut self.draft {
                Draft::Login(settings) => match field {
                    Field::Startup => settings.login_startup_enabled = value,
                    Field::Collection => settings.process_monitoring_enabled = value,
                    _ => {}
                },
                Draft::Notifications(settings) => match field {
                    Field::Traffic => settings.traffic_tip_enable = value,
                    Field::Memory => settings.memory_usage_tip_enable = value,
                    _ => {}
                },
                Draft::Ranking(settings) => match field {
                    Field::Names => settings.show_process_name = value,
                    Field::Area => settings.transparent_area = value,
                    Field::Popup => settings.popup_enabled = value,
                    Field::NativeTooltip => settings.native_tooltip_enabled = value,
                    Field::TaskbarTooltip => settings.taskbar_tooltip_enabled = value,
                    Field::FloatingTooltip => settings.floating_tooltip_enabled = value,
                    _ => {}
                },
                _ => {}
            },
            Message::Number(field, value) => {
                if let Some(value) = value.filter(|value| {
                    value.is_finite() && value.fract() == 0.0 && (0.0..=65535.0).contains(value)
                }) {
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "validated integer range"
                    )]
                    let value = value as u16;
                    self.invalid.remove(&field);
                    match (&mut self.draft, field) {
                        (Draft::Notifications(settings), Field::TrafficValue) => {
                            settings.traffic_tip_value = value;
                        }
                        (Draft::Notifications(settings), Field::MemoryValue) => {
                            if let Ok(value) = u8::try_from(value) {
                                settings.memory_tip_value = value;
                            } else {
                                self.invalid.insert(field);
                            }
                        }
                        (Draft::Ranking(settings), Field::AreaWidth) => {
                            settings.transparent_width = value;
                        }
                        _ => {}
                    }
                } else {
                    self.invalid.insert(field);
                }
            }
            Message::Select(field, Some(index)) => match (&mut self.draft, field) {
                (Draft::Language(settings), Field::Language) => {
                    if let Some(choice) = self.languages.get(index) {
                        *settings = choice.clone();
                    }
                }
                (Draft::Notifications(settings), Field::TrafficUnit) => {
                    settings.traffic_tip_unit = if index == 0 {
                        TrafficUnit::Mb
                    } else {
                        TrafficUnit::Gb
                    }
                }
                (Draft::Ranking(settings), Field::Color) => {
                    if let Some(mode) = [
                        RankingColorMode::System,
                        RankingColorMode::Light,
                        RankingColorMode::Dark,
                    ]
                    .get(index)
                    {
                        settings.color_mode = *mode;
                    }
                }
                (Draft::Shortcuts(choices), Field::FloatingAction | Field::TaskbarAction) => {
                    let (position, host) = if field == Field::FloatingAction {
                        (0, Host::Floating)
                    } else {
                        (1, Host::Taskbar)
                    };
                    if let Some(action) = host.choices().get(index) {
                        choices[position].action = *action;
                    }
                }
                _ => {}
            },
            Message::Text(field, text) => {
                if let Draft::Shortcuts(choices) = &mut self.draft {
                    match field {
                        Field::FloatingProgram => choices[0].program = PathBuf::from(text),
                        Field::TaskbarProgram => choices[1].program = PathBuf::from(text),
                        _ => {}
                    }
                }
            }
            Message::Save => {
                let command = match &self.draft {
                    Draft::Login(settings) => Some(Command::Login(*settings)),
                    Draft::Language(settings) => Some(Command::Language(settings.clone())),
                    Draft::Notifications(settings) => {
                        Some(Command::Notifications(settings.clone()))
                    }
                    Draft::Ranking(settings) => Some(Command::Ranking(settings.clone())),
                    _ => None,
                };
                if self.pending.is_none() && self.invalid.is_empty() {
                    if let Some(command) = command {
                        self.pending = Some(request(input, command));
                    }
                }
            }
            Message::Shortcut(host) => {
                if self.pending.is_none() {
                    if let Draft::Shortcuts(choices) = &self.draft {
                        let choice = choices[usize::from(host == Host::Taskbar)].clone();
                        self.pending = Some(request(input, Command::Shortcut(host, choice)));
                    }
                }
            }
            Message::Select(_, None) => {}
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one projection renders all controls of the five small settings forms"
    )]
    pub fn view(&self, context: &ViewContext<DialogWindow>) -> View {
        let mut body: Vec<View> = vec![info(&self.status, self.error)];
        match &self.draft {
            Draft::Login(settings) => body.extend([
                section(
                    "启动",
                    vec![toggle(
                        context,
                        "登录 Windows 时启动",
                        "保存时应用当前用户的登录启动项",
                        Field::Startup,
                        settings.login_startup_enabled,
                    )],
                ),
                section(
                    "进程监控",
                    vec![toggle(
                        context,
                        "启动后请求进程采集",
                        "基础监控始终可用；采集需要已安装的可选服务",
                        Field::Collection,
                        settings.process_monitoring_enabled,
                    )],
                ),
                super::super::caption(tr("关闭详情窗口不会停止采集；退出程序后释放采集请求。"))
                    .into(),
            ]),
            Draft::Language(selected) => body.extend([
                super::super::card(
                    ComboBox::new()
                        .header(tr("下次启动使用"))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(self.languages.iter().map(|language| {
                            match language.requested() {
                                "system" => tr("跟随系统"),
                                "zh-CN" => "简体中文",
                                "en-US" => "English",
                                other => other,
                            }
                        }))
                        .selected_index(
                            self.languages
                                .iter()
                                .position(|language| language == selected),
                        )
                        .on_selection_changed(context.callback(|value| {
                            super::Message::Form(Message::Select(Field::Language, value))
                        })),
                )
                .into(),
                super::super::caption(tr("修改后将在下次启动生效；当前界面语言保持不变。")).into(),
            ]),
            Draft::Notifications(settings) => body.extend([
                section(
                    "流量提醒",
                    vec![
                        toggle(
                            context,
                            "启用流量提醒",
                            "按今日累计流量判断",
                            Field::Traffic,
                            settings.traffic_tip_enable,
                        ),
                        number(
                            context,
                            "流量阈值",
                            Field::TrafficValue,
                            f64::from(settings.traffic_tip_value),
                            1.0,
                            32767.0,
                        ),
                        choice(
                            context,
                            "流量单位",
                            Field::TrafficUnit,
                            &["MB", "GB"],
                            usize::from(settings.traffic_tip_unit == TrafficUnit::Gb),
                        ),
                    ],
                ),
                section(
                    "内存提醒",
                    vec![
                        toggle(
                            context,
                            "启用内存提醒",
                            "当物理内存使用率达到阈值时提醒",
                            Field::Memory,
                            settings.memory_usage_tip_enable,
                        ),
                        number(
                            context,
                            "内存阈值 (%)",
                            Field::MemoryValue,
                            f64::from(settings.memory_tip_value),
                            1.0,
                            100.0,
                        ),
                    ],
                ),
            ]),
            Draft::Ranking(settings) => body.extend([
                section(
                    "进程显示",
                    vec![
                        toggle(
                            context,
                            "显示进程名称",
                            "影响主窗口和任务栏的进程监控项",
                            Field::Names,
                            settings.show_process_name,
                        ),
                        choice(
                            context,
                            "颜色模式",
                            Field::Color,
                            &[tr("跟随系统"), tr("浅色"), tr("深色")],
                            match settings.color_mode {
                                RankingColorMode::System => 0,
                                RankingColorMode::Light => 1,
                                RankingColorMode::Dark => 2,
                            },
                        ),
                        toggle(
                            context,
                            "启用 Top 5 窗口",
                            "点击进程监控项时打开排行",
                            Field::Popup,
                            settings.popup_enabled,
                        ),
                    ],
                ),
                section(
                    "任务栏排行区域",
                    vec![
                        toggle(
                            context,
                            "显示透明排行区域",
                            "为任务栏中的进程排行入口保留位置",
                            Field::Area,
                            settings.transparent_area,
                        ),
                        number(
                            context,
                            "区域宽度",
                            Field::AreaWidth,
                            f64::from(settings.transparent_width),
                            20.0,
                            500.0,
                        ),
                    ],
                ),
                section(
                    "提示信息",
                    vec![
                        toggle(
                            context,
                            "启用原生提示",
                            "显示进程监控项的悬停提示",
                            Field::NativeTooltip,
                            settings.native_tooltip_enabled,
                        ),
                        toggle(
                            context,
                            "任务栏提示",
                            "显示任务栏的进程排行提示",
                            Field::TaskbarTooltip,
                            settings.taskbar_tooltip_enabled,
                        ),
                        toggle(
                            context,
                            "主窗口提示",
                            "显示主窗口的进程排行提示",
                            Field::FloatingTooltip,
                            settings.floating_tooltip_enabled,
                        ),
                    ],
                ),
            ]),
            Draft::Shortcuts(choices) => {
                for (index, host) in Host::ALL.into_iter().enumerate() {
                    let choice_field = if index == 0 {
                        Field::FloatingAction
                    } else {
                        Field::TaskbarAction
                    };
                    let program_field = if index == 0 {
                        Field::FloatingProgram
                    } else {
                        Field::TaskbarProgram
                    };
                    body.push(section(
                        if index == 0 {
                            "主窗口双击"
                        } else {
                            "任务栏双击"
                        },
                        vec![
                            ComboBox::new()
                                .items_source(host.choices().iter().map(|action| action.label()))
                                .selected_index(
                                    host.choices()
                                        .iter()
                                        .position(|action| *action == choices[index].action),
                                )
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .on_selection_changed(context.callback(move |value| {
                                    super::Message::Form(Message::Select(choice_field, value))
                                }))
                                .into(),
                            TextBox::new()
                                .header(tr("指定程序路径"))
                                .text(choices[index].program.to_string_lossy())
                                .on_text_changed(context.callback(move |text: std::rc::Rc<str>| {
                                    super::Message::Form(Message::Text(
                                        program_field,
                                        text.to_string(),
                                    ))
                                }))
                                .into(),
                        ],
                    ));
                }
            }
            Draft::Invalid => {}
        }
        StackPanel::new().spacing(20.0).children(body).into()
    }
    pub fn actions(&self, context: &ViewContext<DialogWindow>) -> View {
        let enabled = self.pending.is_none()
            && self.invalid.is_empty()
            && !matches!(self.draft, Draft::Invalid);
        if matches!(self.draft, Draft::Shortcuts(_)) {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content(tr("保存主窗口操作"))
                        .is_enabled(enabled)
                        .on_click(
                            context
                                .message(super::Message::Form(Message::Shortcut(Host::Floating))),
                        ),
                    Button::new()
                        .content(tr("保存任务栏操作"))
                        .is_enabled(enabled)
                        .on_click(
                            context.message(super::Message::Form(Message::Shortcut(Host::Taskbar))),
                        ),
                ))
                .into()
        } else {
            Button::new()
                .content(tr("应用并保存"))
                .style(ButtonStyle::Accent)
                .is_enabled(enabled)
                .horizontal_alignment(HorizontalAlignment::Left)
                .automation_id("dialog-apply")
                .on_click(context.message(super::Message::Form(Message::Save)))
                .into()
        }
    }
}

pub(super) fn section(title: &'static str, rows: Vec<View>) -> View {
    StackPanel::new()
        .spacing(10.0)
        .children((
            TextBlock::new()
                .text(tr(title))
                .font_weight(FontWeight::SEMI_BOLD),
            super::super::card(StackPanel::new().spacing(18.0).children(rows)),
        ))
        .into()
}
fn toggle(
    context: &ViewContext<DialogWindow>,
    title: &'static str,
    description: &'static str,
    field: Field,
    value: bool,
) -> View {
    super::super::row(
        title,
        description,
        ToggleSwitch::new()
            .is_on(value)
            .on_content(tr("开"))
            .off_content(tr("关"))
            .automation_name(tr(title))
            .automation_id(format!("form-{field:?}"))
            .on_toggled(
                context.callback(move |value| super::Message::Form(Message::Toggle(field, value))),
            )
            .into(),
    )
}
fn number(
    context: &ViewContext<DialogWindow>,
    title: &'static str,
    field: Field,
    value: f64,
    min: f64,
    max: f64,
) -> View {
    super::super::row(
        title,
        "",
        NumberBox::new()
            .value(value)
            .minimum(min)
            .maximum(max)
            .width(180.0)
            .spin_button_placement_mode(NumberBoxSpinButtonPlacementMode::Inline)
            .automation_name(tr(title))
            .automation_id(format!("form-{field:?}"))
            .on_value_changed(
                context.callback(move |value| super::Message::Form(Message::Number(field, value))),
            )
            .into(),
    )
}
fn choice(
    context: &ViewContext<DialogWindow>,
    title: &'static str,
    field: Field,
    values: &[&str],
    selected: usize,
) -> View {
    super::super::row(
        title,
        "",
        ComboBox::new()
            .items_source(values.iter().copied())
            .selected_index(selected)
            .width(220.0)
            .automation_name(tr(title))
            .automation_id(format!("form-{field:?}"))
            .on_selection_changed(
                context.callback(move |value| super::Message::Form(Message::Select(field, value))),
            )
            .into(),
    )
}
