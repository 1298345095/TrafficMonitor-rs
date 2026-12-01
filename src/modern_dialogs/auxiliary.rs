//! Database and update forms reuse the desktop updater and explicit manual checks.
use super::{
    Button, Command, DialogInput, DialogWindow, Feature, NumberBox, Orientation, StackPanel,
    TextBlock, TextBox, TextWrapping, ToggleSwitch, View, ViewContext, forms, info, mpsc, request,
    tr,
};
use traffic_monitor_rs::{
    geolocation::update::GeoUpdateSettings,
    updates::{UpdateCheck, UpdateSettings},
};
#[derive(Clone)]
pub enum Message {
    Enabled(bool),
    Days(Option<f64>),
    Proxy(String),
    Startup(bool),
    Source(String),
    Save,
    Update,
    Project(bool),
}
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent draft validity, load, feedback and document choices"
)]
pub struct Auxiliary {
    geo: GeoUpdateSettings,
    update: UpdateSettings,
    check: Option<UpdateCheck>,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    status: String,
    error: bool,
    loaded: bool,
    valid_days: bool,
    project: bool,
}
impl Auxiliary {
    pub fn new(snapshot: &super::super::Snapshot, feature: Feature) -> Self {
        let mut value = Self {
            geo: GeoUpdateSettings::default(),
            update: UpdateSettings::default(),
            check: None,
            pending: None,
            status: String::new(),
            error: false,
            loaded: true,
            valid_days: true,
            project: false,
        };
        if let Some(root) = snapshot.root.as_deref() {
            let result = if feature == Feature::Geo {
                GeoUpdateSettings::load(root).map(|settings| value.geo = settings)
            } else {
                UpdateSettings::load(root).map(|settings| value.update = settings)
            };
            if let Err(error) = result {
                value.loaded = false;
                value.error = true;
                value.status = error.to_string();
            }
        }
        value
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "update days are validated as integers in 1..=365 before conversion"
    )]
    pub fn update(&mut self, message: Message, input: &DialogInput) {
        match message {
            Message::Enabled(value) => self.geo.enabled = value,
            Message::Days(value) => {
                self.valid_days =
                    value.is_some_and(|v| v.fract() == 0.0 && (1.0..=365.0).contains(&v));
                if self.valid_days {
                    self.geo.update_days = value.unwrap_or(7.0) as u16;
                }
            }
            Message::Proxy(value) => self.geo.proxy = value,
            Message::Startup(value) => self.update.check_at_startup = value,
            Message::Source(value) => self.update.source = value,
            Message::Project(value) => self.project = value,
            Message::Save | Message::Update
                if self.pending.is_none() && self.loaded && self.valid_days =>
            {
                if input.feature == Feature::Geo {
                    self.pending = Some(request(
                        input,
                        Command::Geo(self.geo.clone(), matches!(message, Message::Update)),
                    ));
                } else if matches!(message, Message::Update) && self.check.is_none() {
                    self.check = Some(UpdateCheck::start(self.update.source.clone()));
                    self.status = tr("正在检查版本…").into();
                    self.error = false;
                } else if matches!(message, Message::Save) {
                    self.pending = Some(request(input, Command::Update(self.update.clone())));
                }
            }
            _ => {}
        }
    }
    pub fn needs_poll(&self) -> bool {
        self.pending.is_some() || self.check.is_some()
    }
    pub fn poll(&mut self) {
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.error = result.is_err();
            self.status = result.unwrap_or_else(|e| e);
        }
        if let Some(result) = self.check.as_ref().and_then(UpdateCheck::poll) {
            self.check = None;
            self.status = result.display_text();
            self.error = matches!(
                result,
                traffic_monitor_rs::updates::UpdateStatus::Unavailable { .. }
            );
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "database and help sections preserve their complete domain settings"
    )]
    pub fn view(
        &self,
        input: &DialogInput,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        if input.feature == Feature::Diagnostics {
            return forms::section("诊断信息",vec![
                TextBlock::new().text(&snapshot.diagnostics).is_text_selection_enabled(true).text_wrapping(TextWrapping::Wrap).into(),
                TextBlock::new().text(tr("最多保留 16 次事件及对应转储。每个 event.txt 记录转储路径和结果，以最后一条 dump_status 为准。")).text_wrapping(TextWrapping::Wrap).into(),
                Button::new().content(tr("打开日志目录")).on_click(context.message(super::Message::Controller(super::super::super::LOGS_CONTROL))).into(),
            ]);
        }
        let send = |m| super::Message::Auxiliary(m);
        let mut rows = vec![info(&self.status, self.error)];
        if input.feature == Feature::Geo {
            rows.push(forms::section(
                "数据库设置",
                vec![
                    ToggleSwitch::new()
                        .header(tr("启用 IP 地理位置查询"))
                        .is_on(self.geo.enabled)
                        .on_content(tr("开"))
                        .off_content(tr("关"))
                        .on_toggled(
                            context.callback(|v| super::Message::Auxiliary(Message::Enabled(v))),
                        )
                        .into(),
                    NumberBox::new()
                        .header(tr("更新周期（天）"))
                        .value(f64::from(self.geo.update_days))
                        .minimum(1.0)
                        .maximum(365.0)
                        .on_value_changed(
                            context.callback(|v| super::Message::Auxiliary(Message::Days(v))),
                        )
                        .into(),
                    TextBox::new()
                        .header(tr("代理 URI（留空使用系统配置）"))
                        .text(&self.geo.proxy)
                        .on_text_changed(context.callback(|v: std::rc::Rc<str>| {
                            super::Message::Auxiliary(Message::Proxy(v.to_string()))
                        }))
                        .into(),
                    TextBlock::new()
                        .text(tr(
                            "数据库只在本机查询，更新由后台处理。关闭查询后不会发起新的自动更新。",
                        ))
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                    Button::new()
                        .content(tr("保存并立即更新"))
                        .is_enabled(
                            self.loaded
                                && self.valid_days
                                && self.pending.is_none()
                                && snapshot.root.is_some(),
                        )
                        .on_click(context.message(send(Message::Update)))
                        .into(),
                ],
            ));
            if let Some(status) = snapshot.geo.as_ref() {
                rows.push(
                    super::super::card(
                        TextBlock::new()
                            .text(crate::geolocation_settings_window::status_text(status))
                            .text_wrapping(TextWrapping::Wrap)
                            .is_text_selection_enabled(true),
                    )
                    .into(),
                );
            }
        } else {
            let document = match (self.project, traffic_monitor_rs::localization::is_chinese()) {
                (false, true) => include_str!("../../docs/help.txt"),
                (false, false) => include_str!("../../docs/help.en.txt"),
                (true, true) => include_str!("../../docs/project.txt"),
                (true, false) => include_str!("../../docs/project.en.txt"),
            };
            rows.push(forms::section(
                "TrafficMonitor-rs",
                vec![
                    TextBlock::new()
                        .text(format!(
                            "{} · {}",
                            env!("CARGO_PKG_VERSION"),
                            traffic_monitor_rs::diagnostics::BUILD_ID
                        ))
                        .is_text_selection_enabled(true)
                        .into(),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((
                            Button::new()
                                .content(tr("使用帮助"))
                                .on_click(context.message(send(Message::Project(false)))),
                            Button::new()
                                .content(tr("本项目说明"))
                                .on_click(context.message(send(Message::Project(true)))),
                        ))
                        .into(),
                    TextBlock::new()
                        .text(document)
                        .text_wrapping(TextWrapping::Wrap)
                        .is_text_selection_enabled(true)
                        .into(),
                ],
            ));
            rows.push(forms::section(
                "版本检查",
                vec![
                    ToggleSwitch::new()
                        .header(tr("启动时检查版本"))
                        .is_on(self.update.check_at_startup)
                        .on_content(tr("开"))
                        .off_content(tr("关"))
                        .on_toggled(
                            context.callback(|v| super::Message::Auxiliary(Message::Startup(v))),
                        )
                        .into(),
                    TextBox::new()
                        .header(tr("Rust 发布清单地址"))
                        .text(&self.update.source)
                        .on_text_changed(context.callback(|v: std::rc::Rc<str>| {
                            super::Message::Auxiliary(Message::Source(v.to_string()))
                        }))
                        .into(),
                    Button::new()
                        .content(tr("立即检查"))
                        .is_enabled(self.check.is_none() && snapshot.root.is_some())
                        .on_click(context.message(send(Message::Update)))
                        .into(),
                ],
            ));
        }
        StackPanel::new().spacing(20.0).children(rows).into()
    }
    pub fn actions(&self, context: &ViewContext<DialogWindow>) -> View {
        Button::new()
            .content(tr("应用并保存"))
            .is_enabled(self.loaded && self.valid_days && self.pending.is_none())
            .on_click(context.message(super::Message::Auxiliary(Message::Save)))
            .into()
    }
}
