//! Owns the editable settings draft and reacts to controller acknowledgments.
use super::{
    Action, DesktopCommand, DeviceChoice, DisplayDraft, Feature, FloatingPreference, Input,
    ShellMessage, Snapshot, dialogs, native, runtime::Event,
};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
use traffic_monitor_rs::{
    display_settings::{MemoryUnit, MonitorItem, NetworkUnit},
    localization::text as tr,
    monitor::CpuUsageMethod,
    ranking_interactions::RankingTarget,
};
use windows_reactor::{Callback, Component, ComponentContext, ComponentTimer, View, ViewContext};

mod draft;
mod pages;
mod view;
use draft::{Draft, retained_choices};

#[derive(Clone, PartialEq)]
pub(super) struct SettingsInput {
    pub(super) common: Input,
    pub(super) shell: Callback<ShellMessage>,
}
impl std::ops::Deref for SettingsInput {
    type Target = Input;
    fn deref(&self) -> &Input {
        &self.common
    }
}

const POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Clone)]
pub(super) enum Message {
    Poll,
    Events,
    Ready,
    Navigate(Option<String>),
    Item(MonitorItem, bool),
    MoveItem(MonitorItem, bool),
    NetworkUnit(Option<usize>),
    MemoryUnit(Option<usize>),
    Interval(Option<f64>),
    CpuUsageMethod(Option<usize>),
    SilentStartup(bool),
    Language(Option<usize>),
    Gpu(Option<usize>),
    Disk(Option<usize>),
    Taskbar(
        traffic_monitor_rs::taskbar_target::TaskbarTargetPreference,
        bool,
    ),
    NativeTaskbarPosition(traffic_monitor_rs::display_settings::NativeTaskbarPosition),
    Network(Option<usize>),
    Floating(FloatingPreference, bool),
    HoverEnabled(RankingTarget, bool),
    Debug(bool),
    Command(DesktopCommand),
    Apply,
    Revert,
    Hide,
}

pub(super) struct SettingsWindow {
    page: String,
    snapshot: Arc<Snapshot>,
    draft: Draft,
    timer: Option<ComponentTimer>,
    status: String,
    error: bool,
    saving: Option<DisplayDraft>,
    hover_save: Option<mpsc::Receiver<Result<String, String>>>,
}

impl Component for SettingsWindow {
    type Input = SettingsInput;
    type Message = Message;

    fn create(input: &SettingsInput, context: &ComponentContext<Self>) -> Self {
        let visible = input.visible;
        let controller = input.controller.clone();
        let _ = context.run_window(move |window| {
            native::install_close_policy(window.as_raw(), visible, controller);
            Message::Ready
        });
        *input.event_notifier.lock().expect("event notifier lock") = Some(context.completion());
        // Drain startup events after installing the native policy, even if no producer has yet
        // seen the notifier. Later events wake this component directly through Reactor.
        let _ = context.sender().send(Message::Events);
        let snapshot = input.snapshot.load_full();
        Self {
            page: "overview".into(),
            draft: Draft::load(
                &snapshot.display,
                snapshot.silent_startup,
                snapshot.gpu_session.as_deref(),
                snapshot.root.as_deref(),
            ),
            snapshot,
            timer: None,
            status: String::new(),
            error: false,
            saving: None,
            hover_save: None,
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Ready
            | Message::Navigate(None)
            | Message::NetworkUnit(None)
            | Message::MemoryUnit(None)
            | Message::CpuUsageMethod(None)
            | Message::Language(None)
            | Message::Gpu(None)
            | Message::Disk(None)
            | Message::Network(None) => {}
            Message::NativeTaskbarPosition(position) => {
                self.draft.display.native_taskbar_position = position;
            }
            Message::Poll => self.poll(context),
            Message::Events => self.events(context),
            Message::Navigate(Some(tag)) => self.page = tag,
            Message::Item(item, checked) => self.draft.set_item(item, checked),
            Message::MoveItem(item, up) => self.draft.move_item(item, up),
            Message::NetworkUnit(Some(index)) => {
                if let Some(unit) = NetworkUnit::ALL.get(index) {
                    self.draft.display.network_unit = *unit;
                }
            }
            Message::MemoryUnit(Some(index)) => {
                if let Some(unit) = MemoryUnit::ALL.get(index) {
                    self.draft.display.memory_unit = *unit;
                }
            }
            Message::Interval(value) => self.draft.display.refresh_ms = value,
            Message::SilentStartup(enabled) => self.draft.silent_startup = enabled,
            Message::CpuUsageMethod(Some(index)) => {
                if let Some(method) = CpuUsageMethod::ALL.get(index) {
                    self.draft.display.cpu_usage_method = *method;
                }
            }
            Message::Language(Some(index)) => {
                if let Some(choice) = self.draft.language_choices().get(index) {
                    self.draft.language = Some(choice.clone());
                }
            }
            Message::Gpu(Some(index)) => {
                if let Some(choice) = self.gpu_choices().get(index) {
                    self.draft.display.gpu.clone_from(&choice.key);
                    self.draft.display.gpu_session.clone_from(&choice.session);
                }
            }
            Message::Disk(Some(index)) => {
                if let Some(choice) = self.disk_choices().get(index) {
                    self.draft.display.disk.clone_from(&choice.key);
                }
            }
            Message::Taskbar(target, checked) => {
                self.draft.display.taskbar = Some(
                    self.draft
                        .display
                        .taskbar
                        .clone()
                        .unwrap_or_default()
                        .with_checked(&target, checked),
                );
            }
            Message::Network(Some(index)) => {
                if let Some((selection, _)) = self.snapshot.networks.get(index) {
                    self.send(context, Action::Network(*selection));
                }
            }
            Message::Floating(command, enabled) => {
                self.send(context, Action::Floating(command, enabled));
            }
            Message::HoverEnabled(target, enabled) => {
                self.set_hover_enabled(context, target, enabled);
            }
            Message::Debug(enabled) => self.send(context, Action::Debug(enabled)),
            Message::Command(command) => self.send(context, Action::Command(command)),
            Message::Apply if self.saving.is_some() => {}
            Message::Apply => match self.draft.save_request() {
                Ok(request) => {
                    self.saving = Some(self.draft.display.clone());
                    self.send(context, Action::Save(Box::new(request)));
                }
                Err(error) => {
                    self.status = error;
                    self.error = true;
                }
            },
            Message::Revert => {
                self.draft = Draft::load(
                    &self.snapshot.display,
                    self.snapshot.silent_startup,
                    self.snapshot.gpu_session.as_deref(),
                    self.snapshot.root.as_deref(),
                );
                self.status.clear();
                self.error = false;
            }
            Message::Hide => {
                self.send(context, Action::Close);
            }
        }
    }

    fn view(&self, _: &SettingsInput, context: &mut ViewContext<Self>) -> View {
        self.settings_view(context)
    }
}

impl SettingsWindow {
    fn set_hover_enabled(
        &mut self,
        context: &ComponentContext<Self>,
        target: RankingTarget,
        enabled: bool,
    ) {
        let current = match target {
            RankingTarget::Floating => self.snapshot.ranking_settings.floating_tooltip_enabled,
            RankingTarget::Taskbar => self.snapshot.ranking_settings.taskbar_tooltip_enabled,
        };
        if current != enabled && self.hover_save.is_none() {
            let (reply, result) = mpsc::channel();
            if context.input().controller.send(Action::Dialog(
                Box::new(dialogs::Command::HoverEnabled(target, enabled)),
                reply,
            )) {
                self.hover_save = Some(result);
                self.timer = Some(context.set_timeout(POLL_INTERVAL, Message::Poll));
            } else {
                self.error = true;
                self.status = tr("ui.cannot_connect_to_the_desktop_controller").into();
            }
        }
    }

    fn poll(&mut self, context: &ComponentContext<Self>) {
        self.timer = None;
        if let Some(result) = self
            .hover_save
            .as_ref()
            .and_then(|reply| reply.try_recv().ok())
        {
            self.hover_save = None;
            self.error = result.is_err();
            self.status = result.unwrap_or_else(|error| error);
        }
        if self.hover_save.is_some() {
            self.timer = Some(context.set_timeout(POLL_INTERVAL, Message::Poll));
        }
    }

    fn events(&mut self, context: &ComponentContext<Self>) {
        self.refresh_snapshot(context);
        let events: Vec<_> = context
            .input()
            .events
            .lock()
            .expect("event lock")
            .try_iter()
            .collect();
        for event in events {
            match event {
                Event::Open(feature) => context.input().shell.call(ShellMessage::Open(feature)),
                Event::Show => {
                    if !self.draft.dirty() && self.saving.is_none() {
                        self.draft.reload_language(self.snapshot.root.as_deref());
                    }
                    let _ = context.run_window(|window| {
                        native::show(window.as_raw());
                        Message::Ready
                    });
                    let _ = context.activate_window();
                }
                Event::Hide => {
                    let _ = context.run_window(|window| {
                        native::hide(window.as_raw());
                        Message::Ready
                    });
                }
                Event::Stop => {
                    let shell = context.input().shell.clone();
                    let _ = context.run_window(move |window| {
                        native::allow_close(window.as_raw());
                        shell.call(ShellMessage::Exit);
                        Message::Ready
                    });
                    // Native work is queued before close, removing the hide-on-close policy.
                    self.timer = None;
                    return;
                }
                Event::Page(page) => self.page = page,
                Event::SnapshotChanged => {}
                Event::DebugSaved(result) => {
                    self.error = result.is_err();
                    self.status = result.map_or_else(
                        |error| error,
                        |()| tr("ui.detailed_debugging_settings_saved").into(),
                    );
                }
                Event::Saved(result) => {
                    let Some(submitted) = self.saving.take() else {
                        continue;
                    };
                    match result {
                        Ok(saved) => {
                            let language_changed = self.draft.acknowledge_saved(&submitted, saved);
                            self.status = tr("ui.settings_applied_and_saved").into();
                            if language_changed {
                                self.status.push(' ');
                                self.status.push_str(tr("ui.changes_apply_on_the_next_start_the_current_interface_language_stays_unchanged"));
                            }
                            self.error = false;
                        }
                        Err(error) => {
                            if let Some(applied) = error.applied {
                                self.draft.acknowledge_saved(&submitted, *applied);
                            }
                            self.status = error.message;
                            self.error = true;
                        }
                    }
                    self.refresh_snapshot(context);
                }
            }
        }
    }

    fn refresh_snapshot(&mut self, context: &ComponentContext<Self>) {
        let snapshot = context.input().snapshot.load_full();
        if self.saving.is_none() {
            self.draft.refresh(
                &snapshot.display,
                snapshot.silent_startup,
                snapshot.gpu_session.as_deref(),
                snapshot.root.as_deref(),
            );
        }
        self.snapshot = snapshot;
    }

    fn send(&mut self, context: &ComponentContext<Self>, action: Action) {
        let is_save = matches!(action, Action::Save(_));
        if !context.input().controller.send(action) {
            if is_save {
                self.saving = None;
            }
            self.error = true;
            self.status = tr("ui.cannot_connect_to_the_desktop_controller").into();
        }
    }

    fn gpu_choices(&self) -> Vec<DeviceChoice> {
        retained_choices(
            &self.snapshot.gpus,
            self.draft.display.gpu.as_deref(),
            self.draft.display.gpu_session.as_deref(),
        )
    }
    fn disk_choices(&self) -> Vec<DeviceChoice> {
        retained_choices(
            &self.snapshot.disks,
            self.draft.display.disk.as_deref(),
            None,
        )
    }
}
