//! Ordinary feature windows share Reactor's application lifetime and typed controller boundary.
use super::{Input, ShellMessage};
use std::{sync::mpsc, time::Duration};
use traffic_monitor_rs::{
    host_shortcuts::{Host, ShortcutChoice},
    localization::text as tr,
    login::LoginSettings,
    notifications::NotificationSettings,
    process_ranking::ProcessRankingSettings,
    service::ServiceAction,
};
use windows_reactor::{
    Border, Button, ButtonStyle, CalendarDatePicker, Callback, CheckBox, Color, ColorPicker,
    ComboBox, Component, ComponentContext, ComponentTimer, DateTime, EncodedImage, Expander,
    FontIcon, FontWeight, Grid, GridLength, HorizontalAlignment, Image, InfoBar, InfoBarSeverity,
    ItemsRepeater, NumberBox, NumberBoxSpinButtonPlacementMode, Orientation, ProgressRing,
    ScrollBarVisibility, ScrollViewer, StackPanel, SystemBackdrop, TextBlock, TextBox,
    TextTrimming, TextWrapping, ThemeBrush, Thickness, VerticalAlignment, View, ViewContext,
    VirtualSource, WindowConstraints, WindowTheme, WindowVisuals,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Feature {
    Hover,
    Network,
    History,
    Service,
    Skin,
    Appearance,
    Login,
    Shortcuts,
    Notifications,
    Ranking,
    RankingOptions,
    Details,
    Geo,
    HistoryImport,
    ProcessImport,
    HostImport,
    Help,
    Diagnostics,
}

impl Feature {
    pub const ALL: [Self; 17] = [
        Self::Network,
        Self::History,
        Self::Service,
        Self::Skin,
        Self::Appearance,
        Self::Login,
        Self::Shortcuts,
        Self::Notifications,
        Self::Ranking,
        Self::RankingOptions,
        Self::Details,
        Self::Geo,
        Self::HistoryImport,
        Self::ProcessImport,
        Self::HostImport,
        Self::Help,
        Self::Diagnostics,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Hover => "hover",
            Self::Network => "network",
            Self::History => "history",
            Self::Service => "service",
            Self::Skin => "skin",
            Self::Appearance => "appearance",
            Self::Login => "login",
            Self::Shortcuts => "shortcuts",
            Self::Notifications => "notifications",
            Self::Ranking => "ranking",
            Self::RankingOptions => "ranking-options",
            Self::Details => "details",
            Self::Geo => "geo",
            Self::HistoryImport => "history-import",
            Self::ProcessImport => "process-import",
            Self::HostImport => "host-import",
            Self::Help => "help",
            Self::Diagnostics => "diagnostics",
        }
    }
    pub fn title(self) -> &'static str {
        tr(match self {
            Self::Network => "ui.network_details",
            Self::History => "ui.history",
            Self::Service => "ui.optional_process_collection_service",
            Self::Skin => "ui.skins_and_layout",
            Self::Appearance => "ui.taskbar_appearance",
            Self::Login => "ui.startup_and_process_monitoring",
            Self::Shortcuts => "ui.shortcuts",
            Self::Notifications => "ui.notify",
            Self::Hover | Self::Ranking => "ui.top_5_processes_2",
            Self::RankingOptions => "ui.ranking_settings",
            Self::Details => "ui.live_process_details_2",
            Self::Geo => "ui.ip_geolocation_database",
            Self::HistoryImport => "ui.import_traffic_history",
            Self::ProcessImport => "ui.import_process_history",
            Self::HostImport => "ui.import_original_settings",
            Self::Help => "ui.help_and_version",
            Self::Diagnostics => "ui.diagnostics",
        })
    }
    pub fn command(command: u16) -> Option<Self> {
        Some(match command {
            super::super::OPEN_NETWORK_DETAILS => Self::Network,
            super::super::OPEN_HISTORY => Self::History,
            crate::service_panel::OPEN => Self::Service,
            super::super::CHOOSE_SKIN => Self::Skin,
            super::super::OPEN_APPEARANCE => Self::Appearance,
            super::super::OPEN_LOGIN_SETTINGS => Self::Login,
            super::super::OPEN_SHORTCUTS => Self::Shortcuts,
            super::super::OPEN_NOTIFICATIONS => Self::Notifications,
            super::super::OPEN_PROCESS_RANKING => Self::Ranking,
            super::super::OPEN_RANKING_OPTIONS => Self::RankingOptions,
            super::super::OPEN_PROCESS_DETAILS => Self::Details,
            super::super::OPEN_GEO_DATABASE => Self::Geo,
            super::super::OPEN_HISTORY_IMPORT => Self::HistoryImport,
            super::super::OPEN_PROCESS_IMPORT => Self::ProcessImport,
            super::super::OPEN_HOST_SETTINGS_IMPORT => Self::HostImport,
            super::super::OPEN_HELP => Self::Help,
            super::super::CRASHES_CONTROL => Self::Diagnostics,
            _ => return None,
        })
    }
}

pub(crate) enum Command {
    Service(ServiceAction),
    RefreshService,
    ProcessRefresh(u32),
    Login(LoginSettings),
    Shortcut(Host, ShortcutChoice),
    Notifications(NotificationSettings),
    Ranking(ProcessRankingSettings),
    HoverEnabled(
        traffic_monitor_rs::ranking_interactions::RankingTarget,
        bool,
    ),
    HistoryView(traffic_monitor_rs::history_browser::BrowserSettings),
    Geo(
        traffic_monitor_rs::geolocation::update::GeoUpdateSettings,
        bool,
    ),
    Update(traffic_monitor_rs::updates::UpdateSettings),
    ServiceLogs,
    Skin(
        traffic_monitor_rs::skins::SkinSettings,
        traffic_monitor_rs::skins::SkinThemeSettings,
    ),
    Appearance(Box<traffic_monitor_rs::taskbar_appearance::Appearance>),
    DetailsSettings(traffic_monitor_rs::process_details::ProcessDetailsSettings),
    HistoryImport(traffic_monitor_rs::history::LegacyHistoryImport),
    HostImport(
        Box<traffic_monitor_rs::host_settings::HostSettingsImport>,
        traffic_monitor_rs::host_settings::ReimportPolicy,
    ),
    ProcessImport(
        traffic_monitor_rs::process_import::ProcessImportWorker,
        traffic_monitor_rs::process_import::PreparedImport,
    ),
}
pub(crate) type Reply = mpsc::Sender<Result<String, String>>;

#[derive(Clone, PartialEq)]
pub(super) struct DialogInput {
    pub feature: Feature,
    pub common: Input,
    pub shell: Callback<ShellMessage>,
}

#[derive(Clone)]
pub(super) enum Message {
    Poll,
    Close,
    Open(Feature),
    Controller(u16),
    Form(forms::Message),
    Service(service::Message),
    Network(network::Message),
    History(history::Message),
    Auxiliary(auxiliary::Message),
    Appearance(appearance::Message),
    Process(process::Message),
    Import(imports::Message),
}

pub(super) struct DialogWindow {
    input: DialogInput,
    model: Model,
    timer: Option<ComponentTimer>,
}
enum Model {
    Form(forms::Form),
    Service(service::Service),
    Network(network::Network),
    History(history::History),
    Auxiliary(auxiliary::Auxiliary),
    Appearance(appearance::Editor),
    Process(process::Process),
    Import(imports::Import),
}

impl Model {
    fn needs_poll(&self) -> bool {
        match self {
            Self::Form(model) => model.needs_poll(),
            Self::Appearance(model) => model.needs_poll(),
            Self::Auxiliary(model) => model.needs_poll(),
            Self::Import(model) => model.needs_poll(),
            Self::Network(_) | Self::History(_) | Self::Service(_) | Self::Process(_) => true,
        }
    }
}

impl Component for DialogWindow {
    type Input = DialogInput;
    type Message = Message;
    fn create(input: &DialogInput, context: &ComponentContext<Self>) -> Self {
        input.shell.call(ShellMessage::Opened(input.feature));
        let controller = input.common.controller.clone();
        let _ = context.run_window(move |window| {
            super::native::set_icon(window.as_raw(), &controller);
            Message::Import(imports::Message::Dpi(super::native::dpi(window.as_raw())))
        });
        let snapshot = input.common.snapshot.lock().expect("snapshot lock").clone();
        let model = match input.feature {
            Feature::Hover => unreachable!("hover has a dedicated passive component"),
            Feature::Network => Model::Network(network::Network::new()),
            Feature::History => Model::History(history::History::new(&snapshot)),
            Feature::Service => Model::Service(service::Service::new(&snapshot)),
            Feature::Login
            | Feature::Shortcuts
            | Feature::Notifications
            | Feature::RankingOptions => Model::Form(forms::Form::new(input.feature, &snapshot)),
            Feature::Geo | Feature::Help | Feature::Diagnostics => {
                Model::Auxiliary(auxiliary::Auxiliary::new(&snapshot, input.feature))
            }
            Feature::Skin | Feature::Appearance => {
                Model::Appearance(appearance::Editor::new(&snapshot, input.feature))
            }
            Feature::Details | Feature::Ranking => Model::Process(process::Process::new(&snapshot)),
            Feature::HostImport | Feature::ProcessImport | Feature::HistoryImport => {
                Model::Import(imports::Import::new())
            }
        };
        let timer = model
            .needs_poll()
            .then(|| context.set_timeout(Duration::from_millis(200), Message::Poll));
        Self {
            input: input.clone(),
            model,
            timer,
        }
    }
    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Close => {
                self.timer = None;
                let _ = context.close_window();
                return;
            }
            Message::Open(feature) => self.input.shell.call(ShellMessage::Open(feature)),
            Message::Controller(command) => {
                self.input
                    .common
                    .controller
                    .send(super::Action::Command(command));
            }
            Message::Poll => {
                self.timer = None;
                let snapshot = self
                    .input
                    .common
                    .snapshot
                    .lock()
                    .expect("snapshot lock")
                    .clone();
                match &mut self.model {
                    Model::Network(model) => model.poll(&snapshot),
                    Model::History(model) => model.poll(&snapshot, &self.input, context),
                    Model::Form(model) => model.poll(),
                    Model::Service(model) => model.poll(),
                    Model::Auxiliary(model) => model.poll(),
                    Model::Appearance(model) => model.poll(),
                    Model::Process(model) => model.poll(&snapshot, &self.input),
                    Model::Import(model) => model.poll(),
                }
            }
            Message::Auxiliary(message) => {
                if let Model::Auxiliary(model) = &mut self.model {
                    model.update(message, &self.input);
                }
            }
            Message::Appearance(message) => {
                if let Model::Appearance(model) = &mut self.model {
                    model.update(message, &self.input);
                }
            }
            Message::Process(message) => {
                if let Model::Process(model) = &mut self.model {
                    model.update(message);
                }
            }
            Message::Import(message) => {
                if let Model::Import(model) = &mut self.model {
                    model.update(message, &self.input);
                }
            }
            Message::Form(message) => {
                if let Model::Form(model) = &mut self.model {
                    model.update(message, &self.input);
                }
            }
            Message::Network(message) => {
                if let Model::Network(model) = &mut self.model {
                    model.update(message);
                }
            }
            Message::History(message) => {
                if let Model::History(model) = &mut self.model {
                    model.update(message);
                }
            }
            Message::Service(message) => {
                if let Model::Service(model) = &mut self.model {
                    model.update(message, &self.input);
                }
            }
        }
        if self.model.needs_poll() {
            if self.timer.is_none() {
                self.timer = Some(context.set_timeout(Duration::from_millis(200), Message::Poll));
            }
        } else {
            self.timer = None;
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one frame renders the complete set of feature variants"
    )]
    fn view(&self, _: &DialogInput, context: &mut ViewContext<Self>) -> View {
        let snapshot = self
            .input
            .common
            .snapshot
            .lock()
            .expect("snapshot lock")
            .clone();
        let theme = if matches!(
            self.input.feature,
            Feature::Details | Feature::Ranking | Feature::RankingOptions
        ) {
            match snapshot.process_theme {
                traffic_monitor_rs::process_ranking::RankingColorMode::System => {
                    WindowTheme::System
                }
                traffic_monitor_rs::process_ranking::RankingColorMode::Dark => WindowTheme::Dark,
                traffic_monitor_rs::process_ranking::RankingColorMode::Light => WindowTheme::Light,
            }
        } else {
            WindowTheme::System
        };
        context.window_visuals(
            WindowVisuals::new()
                .client_size(
                    if self.input.feature == Feature::Details {
                        1180.0
                    } else if self.input.feature == Feature::Ranking {
                        880.0
                    } else {
                        940.0
                    },
                    if self.input.feature == Feature::Ranking {
                        600.0
                    } else {
                        760.0
                    },
                )
                .constraints(WindowConstraints {
                    min_width: Some(if self.input.feature == Feature::Details {
                        1000.0
                    } else {
                        720.0
                    }),
                    min_height: Some(if self.input.feature == Feature::Ranking {
                        600.0
                    } else {
                        520.0
                    }),
                    ..Default::default()
                })
                .theme(theme)
                .backdrop(SystemBackdrop::Mica),
        );
        let (body, actions) = match &self.model {
            Model::Network(model) => (model.view(&snapshot, context), View::from("")),
            Model::History(model) => (model.view(context), model.actions(context)),
            Model::Form(model) => (model.view(context), model.actions(context)),
            Model::Service(model) => (model.view(&snapshot, context), View::from("")),
            Model::Auxiliary(model) => (
                model.view(&self.input, &snapshot, context),
                if self.input.feature == Feature::Diagnostics {
                    View::from("")
                } else {
                    model.actions(context)
                },
            ),
            Model::Appearance(model) => (
                model.view(self.input.feature, &snapshot, context),
                model.actions(context),
            ),
            Model::Process(model) => (
                model.view(self.input.feature, &snapshot, context),
                View::from(""),
            ),
            Model::Import(model) => (
                model.view(self.input.feature, context),
                model.actions(context),
            ),
        };
        let frame = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .children((
                TextBlock::new()
                    .text(self.input.feature.title())
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .margin(Thickness::new(28.0, 22.0, 28.0, 16.0)),
                Border::new()
                    .grid_row(1)
                    .padding(Thickness::new(28.0, 0.0, 28.0, 24.0))
                    .content(if matches!(self.model, Model::Process(_)) {
                        body
                    } else {
                        ScrollViewer::new()
                            .automation_id("feature-scroller")
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                            .content(body)
                            .into()
                    }),
                Border::new()
                    .grid_row(2)
                    .padding(Thickness::xy(28.0, 16.0))
                    .background(ThemeBrush::CardBackground)
                    .border_brush(ThemeBrush::CardStroke)
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::Auto])
                            .column_spacing(12.0)
                            .children((
                                actions,
                                Button::new()
                                    .grid_column(1)
                                    .content(tr("ui.close"))
                                    .automation_id("feature-close")
                                    .on_click(context.message(Message::Close)),
                            )),
                    ),
            ));
        context.window_frame(self.input.feature.title(), frame)
    }
}

impl Drop for DialogWindow {
    fn drop(&mut self) {
        self.timer = None;
        self.input
            .shell
            .call(ShellMessage::Closed(self.input.feature));
    }
}

fn request(input: &DialogInput, command: Command) -> mpsc::Receiver<Result<String, String>> {
    let (sender, receiver) = mpsc::channel();
    input
        .common
        .controller
        .send(super::Action::Dialog(command, sender));
    receiver
}
fn info(text: &str, error: bool) -> View {
    InfoBar::new()
        .is_open(!text.is_empty())
        .is_closable(false)
        .message(text)
        .severity(if error {
            InfoBarSeverity::Error
        } else {
            InfoBarSeverity::Informational
        })
        .into()
}

#[path = "modern_dialogs/forms.rs"]
mod forms;
#[path = "modern_dialogs/history.rs"]
mod history;
#[path = "modern_dialogs/network.rs"]
mod network;
#[path = "modern_dialogs/service.rs"]
mod service;

#[path = "modern_dialogs/auxiliary.rs"]
mod auxiliary;

#[path = "modern_dialogs/appearance.rs"]
mod appearance;

#[path = "modern_dialogs/icons.rs"]
pub(super) mod icons;
#[path = "modern_dialogs/process.rs"]
mod process;

#[path = "modern_dialogs/imports.rs"]
mod imports;
