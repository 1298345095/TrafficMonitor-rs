use super::{
    Button, ComboBox, Command, DialogInput, DialogWindow, Feature, Orientation, ServiceAction,
    StackPanel, TextBlock, TextWrapping, View, ViewContext, forms, info, mpsc, request, tr,
};
#[derive(Clone)]
pub enum Message {
    Manage(ServiceAction),
    Refresh,
    Logs,
    Collect(bool),
    Period(Option<usize>),
    SavePeriod,
}
pub struct Service {
    period: usize,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    status: String,
    error: bool,
    location: String,
}
impl Service {
    pub fn new(snapshot: &super::super::Snapshot) -> Self {
        let period = snapshot
            .monitor
            .as_ref()
            .and_then(|monitor| {
                monitor
                    .snapshot()
                    .refresh
                    .settings
                    .as_ref()
                    .map(|settings| settings.refresh_ms)
            })
            .and_then(|ms| {
                traffic_monitor_rs::process_refresh::CHOICES
                    .iter()
                    .position(|choice| *choice == ms)
            })
            .unwrap_or(1);
        let location = if snapshot.root.is_some() {
            traffic_monitor_rs::service::ServiceLocation::resolve().map_or_else(
                |error| error.to_string(),
                |location| {
                    format!(
                        "{}\n{}",
                        location.executable.display(),
                        location.diagnostics.display()
                    )
                },
            )
        } else {
            String::new()
        };
        Self {
            period,
            pending: None,
            status: String::new(),
            error: false,
            location,
        }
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
    pub fn update(&mut self, message: Message, input: &DialogInput) {
        match message {
            Message::Period(Some(index)) => self.period = index,
            Message::Period(None) => {}
            Message::Collect(enabled) => {
                input
                    .common
                    .controller
                    .send(super::super::Action::Command(if enabled {
                        super::super::super::ENABLE_COLLECTION
                    } else {
                        super::super::super::DISABLE_COLLECTION
                    }));
            }
            other => {
                if self.pending.is_none() {
                    let command = match other {
                        Message::Manage(action) => Some(Command::Service(action)),
                        Message::Refresh => Some(Command::RefreshService),
                        Message::Logs => Some(Command::ServiceLogs),
                        Message::SavePeriod => traffic_monitor_rs::process_refresh::CHOICES
                            .get(self.period)
                            .map(|ms| Command::ProcessRefresh(*ms)),
                        _ => None,
                    };
                    if let Some(command) = command {
                        self.pending = Some(request(input, command));
                    }
                }
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "service controls and observed status share one availability policy"
    )]
    pub fn view(
        &self,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        let monitor = snapshot
            .monitor
            .as_ref()
            .map(traffic_monitor_rs::process_monitor::ProcessMonitorHandle::snapshot);
        let enabled = monitor.is_some() && self.pending.is_none();
        let state = monitor
            .as_ref()
            .map_or(tr("ui.collection_service_disconnected"), |view| {
                view.text.as_str()
            });
        let mut rows: Vec<View> = vec![
            info(
                state,
                monitor
                    .as_ref()
                    .is_some_and(|view| view.windows_error.is_some()),
            ),
            info(&self.status, self.error),
        ];
        let button = |title: &'static str, message: Message| {
            Button::new()
                .content(tr(title))
                .is_enabled(enabled)
                .on_click(context.message(super::Message::Service(message)))
        };
        rows.push(forms::section(
            "ui.service_management",
            vec![
                StackPanel::new()
                    .spacing(8.0)
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .children((
                                button(
                                    "ui.install_administrator",
                                    Message::Manage(ServiceAction::Install),
                                ),
                                button("ui.start_service", Message::Manage(ServiceAction::Start)),
                                button("ui.stop_service", Message::Manage(ServiceAction::Stop)),
                            )),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .children((
                                button(
                                    "ui.update_administrator",
                                    Message::Manage(ServiceAction::Update),
                                ),
                                button(
                                    "ui.uninstall_administrator",
                                    Message::Manage(ServiceAction::Uninstall),
                                ),
                                button("ui.refresh_status", Message::Refresh),
                                button("ui.open_service_logs", Message::Logs),
                            )),
                    ))
                    .into(),
                TextBlock::new()
                    .text(&self.location)
                    .is_text_selection_enabled(true)
                    .text_wrapping(TextWrapping::Wrap)
                    .opacity(0.65)
                    .into(),
            ],
        ));
        rows.push(forms::section(
            "ui.process_collection",
            vec![
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .children((
                        button("ui.request_collection", Message::Collect(true)),
                        button("ui.release_collection_request", Message::Collect(false)),
                        Button::new()
                            .content(tr("ui.live_process_details_2"))
                            .on_click(context.message(super::Message::Open(Feature::Details))),
                    ))
                    .into(),
                ComboBox::new()
                    .header(tr("ui.process_data_refresh"))
                    .items_source(
                        traffic_monitor_rs::process_refresh::CHOICES
                            .iter()
                            .map(|ms| format!("{ms} ms")),
                    )
                    .selected_index(self.period)
                    .on_selection_changed(
                        context.callback(|value| super::Message::Service(Message::Period(value))),
                    )
                    .into(),
                button("ui.save_process_data_refresh", Message::SavePeriod).into(),
            ],
        ));
        if let Some(monitor) = monitor.as_ref() {
            rows.push(
                super::super::card(
                    StackPanel::new().spacing(12.0).children((
                        TextBlock::new()
                            .text(crate::service_panel::refresh_text(monitor))
                            .text_wrapping(TextWrapping::Wrap),
                        TextBlock::new()
                            .text(crate::service_panel::traffic_text(
                                monitor.tcp.as_deref(),
                                &monitor.text,
                            ))
                            .text_wrapping(TextWrapping::Wrap)
                            .is_text_selection_enabled(true),
                    )),
                )
                .into(),
            );
        }
        StackPanel::new().spacing(20.0).children(rows).into()
    }
}
