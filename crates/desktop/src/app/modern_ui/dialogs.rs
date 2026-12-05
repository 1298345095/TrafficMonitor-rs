//! Ordinary feature windows share Reactor's application lifetime and typed controller boundary.
use super::{DesktopCommand, Input, ShellMessage, Snapshot};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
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

pub(crate) use super::super::ui_protocol::{Command, Feature};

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
    Controller(DesktopCommand),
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
    snapshot: Arc<Snapshot>,
    model: Model,
    timer: Option<ComponentTimer>,
}
enum Model {
    Form(forms::Form),
    Service(service::Service),
    Network(network::Network),
    History(history::History),
    Auxiliary(auxiliary::Auxiliary),
    Appearance(Box<appearance::Editor>),
    Process(Box<process::Process>),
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
        let snapshot = input.common.snapshot.load_full();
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
                Model::Appearance(Box::new(appearance::Editor::new(&snapshot, input.feature)))
            }
            Feature::Details | Feature::Ranking => {
                Model::Process(Box::new(process::Process::new(&snapshot, input.feature)))
            }
            Feature::HostImport | Feature::ProcessImport | Feature::HistoryImport => {
                Model::Import(imports::Import::new())
            }
        };
        let timer = model
            .needs_poll()
            .then(|| context.set_timeout(Duration::from_millis(200), Message::Poll));
        Self {
            input: input.clone(),
            snapshot,
            model,
            timer,
        }
    }
    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        // Event handling and the following frame use the same immutable publication.
        self.snapshot = self.input.common.snapshot.load_full();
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
                let snapshot = self.snapshot.as_ref();
                match &mut self.model {
                    Model::Network(model) => model.poll(snapshot),
                    Model::History(model) => model.poll(snapshot, &self.input, context),
                    Model::Form(model) => model.poll(),
                    Model::Service(model) => model.poll(),
                    Model::Auxiliary(model) => model.poll(),
                    Model::Appearance(model) => model.poll(),
                    Model::Process(model) => model.poll(snapshot, &self.input),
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
                    model.update(message, &self.input, context);
                }
            }
            Message::Process(message) => {
                if let Model::Process(model) = &mut self.model {
                    model.update(message);
                }
            }
            Message::Import(message) => {
                if let Model::Import(model) = &mut self.model {
                    model.update(message, &self.input, context);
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
        let snapshot = self.snapshot.as_ref();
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
            Model::Network(model) => (model.view(snapshot, context), View::from("")),
            Model::History(model) => (model.view(context), model.actions(context)),
            Model::Form(model) => (model.view(context), model.actions(context)),
            Model::Service(model) => (model.view(snapshot, context), View::from("")),
            Model::Auxiliary(model) => (
                model.view(&self.input, snapshot, context),
                if self.input.feature == Feature::Diagnostics {
                    View::from("")
                } else {
                    model.actions(context)
                },
            ),
            Model::Appearance(model) => (
                model.view(self.input.feature, snapshot, context),
                model.actions(context),
            ),
            Model::Process(model) => (
                model.view(self.input.feature, snapshot, context),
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

pub(super) type CommandReply = mpsc::Receiver<Result<String, String>>;

fn request(input: &DialogInput, command: Command) -> CommandReply {
    let (sender, receiver) = mpsc::channel();
    input
        .common
        .controller
        .send(super::Action::Dialog(Box::new(command), sender));
    receiver
}

fn poll_reply(pending: &mut Option<CommandReply>) -> Option<Result<String, String>> {
    let result = match pending.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return None,
        Err(mpsc::TryRecvError::Disconnected) => {
            Err(tr("ui.cannot_connect_to_the_desktop_controller").into())
        }
    };
    *pending = None;
    Some(result)
}

pub(super) fn poll_reply_status(
    pending: &mut Option<CommandReply>,
    status: &mut String,
    error: &mut bool,
) {
    if let Some(result) = poll_reply(pending) {
        *error = result.is_err();
        *status = result.unwrap_or_else(|error| error);
    }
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

mod forms;
mod history;
mod network;
mod service;

mod auxiliary;

mod appearance;

pub(super) mod icons;
mod process;

mod imports;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_reply_stays_pending_until_a_result_or_disconnect() {
        let (sender, receiver) = mpsc::channel();
        let mut pending = Some(receiver);
        assert_eq!(poll_reply(&mut pending), None);
        assert!(pending.is_some());

        sender.send(Ok("saved".into())).unwrap();
        drop(sender);
        assert_eq!(poll_reply(&mut pending), Some(Ok("saved".into())));
        assert!(pending.is_none());

        let (sender, receiver) = mpsc::channel();
        pending = Some(receiver);
        drop(sender);
        assert_eq!(
            poll_reply(&mut pending),
            Some(Err(tr("ui.cannot_connect_to_the_desktop_controller").into()))
        );
        assert!(pending.is_none());
    }
}
