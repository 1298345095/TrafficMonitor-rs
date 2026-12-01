//! `WinUI` settings on its STA thread. Only owned Rust values cross the controller boundary.
use std::{
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    floating::FloatingSettings,
    localization::{LanguageSettings, LanguageStore, text as tr},
    monitor::{CpuUsageMethod, NetworkSelection},
    ranking_interactions::RankingTarget,
};
use windows_reactor::{
    App, Application, ApplicationContext, ApplicationView, ApplicationViewContext, Border, Button,
    ButtonStyle, Callback, CheckBox, ComboBox, Component, ComponentContext, ComponentTimer,
    Expander, FontWeight, Grid, GridLength, HorizontalAlignment, Icon, InfoBar, InfoBarSeverity,
    NavigationView, NavigationViewBackButtonVisible, NavigationViewItem,
    NavigationViewPaneDisplayMode, NumberBox, NumberBoxSpinButtonPlacementMode, Orientation,
    ScrollBarVisibility, ScrollViewer, StackPanel, SystemBackdrop, TextBlock, TextWrapping,
    ThemeBrush, Thickness, ToggleSwitch, VerticalAlignment, View, ViewContext, WindowConstraints,
    WindowTheme, WindowVisuals,
};

#[path = "modern_hover.rs"]
mod hover;
#[path = "modern_ui_native.rs"]
mod native;

#[cfg(test)]
#[path = "modern_ui_test.rs"]
mod native_tests;

#[path = "modern_dialogs.rs"]
pub(super) mod dialogs;

#[derive(Clone)]
pub(super) enum ShellMessage {
    Open(dialogs::Feature),
    Opened(dialogs::Feature),
    Closed(dialogs::Feature),
    Exit,
}
struct Shell {
    windows: std::collections::BTreeSet<dialogs::Feature>,
    exiting: bool,
}
impl Application for Shell {
    type Input = Input;
    type Message = ShellMessage;
    fn create(_: &Input, context: &ApplicationContext<Self>) -> Self {
        context.show_window("hover");
        context.show_window("settings");
        Self {
            windows: std::collections::BTreeSet::new(),
            exiting: false,
        }
    }
    fn update(&mut self, message: ShellMessage, context: &ApplicationContext<Self>) {
        match message {
            ShellMessage::Open(feature) => {
                if !self.exiting {
                    context.show_window(feature.key());
                }
            }
            ShellMessage::Opened(feature) => {
                self.windows.insert(feature);
            }
            ShellMessage::Closed(feature) => {
                self.windows.remove(&feature);
                if self.exiting && self.windows.is_empty() {
                    context.exit();
                }
            }
            ShellMessage::Exit => {
                self.exiting = true;
                if self.windows.is_empty() {
                    context.exit();
                }
            }
        }
    }
    fn view(&self, input: &Input, context: &ApplicationViewContext<Self>) -> ApplicationView {
        let mut windows = ApplicationView::new().window::<SettingsWindow>(
            "settings",
            SettingsInput {
                common: input.clone(),
                shell: context.forward(),
            },
        );
        if !self.exiting {
            windows = windows.window::<hover::HoverWindow>(
                "hover",
                hover::HoverInput {
                    common: input.clone(),
                    shell: context.forward(),
                },
            );
        }
        // Remove declarations first so Reactor closes/disposes children while the dispatcher
        // still runs. Exit only after their drop acknowledgments: the 2.7 runtime crashed
        // in input/composition cleanup when global Exit ran with secondary windows alive.
        for feature in dialogs::Feature::ALL.into_iter().filter(|_| !self.exiting) {
            windows = windows.window::<dialogs::DialogWindow>(
                feature.key(),
                dialogs::DialogInput {
                    feature,
                    common: input.clone(),
                    shell: context.forward(),
                },
            );
        }
        windows
    }
}
#[derive(Clone, PartialEq)]
struct SettingsInput {
    common: Input,
    shell: Callback<ShellMessage>,
}
impl std::ops::Deref for SettingsInput {
    type Target = Input;
    fn deref(&self) -> &Input {
        &self.common
    }
}

const POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeviceChoice {
    pub key: Option<String>,
    pub session: Option<String>,
    pub label: String,
}

#[derive(Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "read-only projection of independent monitoring, logging and startup preferences"
)]
pub(super) struct Snapshot {
    pub display: DisplaySettings,
    pub silent_startup: bool,
    pub root: Option<std::path::PathBuf>,
    pub monitor: Option<traffic_monitor_rs::process_monitor::ProcessMonitorHandle>,
    pub base: Option<Arc<traffic_monitor_rs::monitor::BaseSnapshot>>,
    pub history: Option<Arc<traffic_monitor_rs::monitor::HistorySnapshot>>,
    pub geo: Option<traffic_monitor_rs::geolocation::update::GeoUpdateStatus>,
    pub geo_enabled: bool,
    pub diagnostics: String,
    pub process: Option<Arc<traffic_monitor_rs::process_monitor::ProcessMonitorView>>,
    pub process_settings: Option<traffic_monitor_rs::process_details::ProcessDetailsSettings>,
    pub process_theme: traffic_monitor_rs::process_ranking::RankingColorMode,
    pub ranking_settings: traffic_monitor_rs::process_ranking::ProcessRankingSettings,
    pub floating: FloatingSettings,
    pub metrics: Vec<(String, String)>,
    pub networks: Vec<(NetworkSelection, String)>,
    pub network: NetworkSelection,
    pub gpus: Vec<DeviceChoice>,
    pub disks: Vec<DeviceChoice>,
    pub collection: bool,
    pub debug: bool,
    pub gpu_session: Option<String>,
    pub taskbars: Vec<(
        traffic_monitor_rs::taskbar_target::TaskbarTargetPreference,
        String,
    )>,
}

pub(super) enum Action {
    Hover(HoverAction),
    Dialog(dialogs::Command, dialogs::Reply),
    Close,
    Save(
        DisplaySettings,
        Option<String>,
        Option<LanguageSettings>,
        Option<bool>,
    ),
    Network(NetworkSelection),
    Floating(u16, bool),
    Debug(bool),
    Command(u16),
    Failed(String),
}

#[derive(Clone, Copy)]
pub(super) enum HoverAction {
    Pin(bool),
    Details,
    Close,
}

pub(super) type SavedSettings = (
    DisplaySettings,
    Option<String>,
    Option<LanguageSettings>,
    Option<bool>,
);

enum Event {
    Open(dialogs::Feature),
    Show,
    Hide,
    Saved(Result<SavedSettings, String>),
    Stop,
    Page(String),
}

#[derive(Clone)]
struct Controller {
    sender: mpsc::Sender<Action>,
    window: isize,
}

impl Controller {
    fn send(&self, action: Action) -> bool {
        if self.sender.send(action).is_err() {
            return false;
        }
        native::wake(self.window)
    }
}

/// The controller retains the thread until the desktop exits, including while settings are hidden.
pub(super) struct ModernUi {
    hover: traffic_monitor_rs::ranking_interactions::HoverCardBridge,
    snapshot: Arc<Mutex<Snapshot>>,
    events: mpsc::Sender<Event>,
    actions: mpsc::Receiver<Action>,
    thread: Option<JoinHandle<()>>,
}

impl ModernUi {
    pub fn start(snapshot: Snapshot, window: isize, visible: bool) -> std::io::Result<Self> {
        let hover = traffic_monitor_rs::ranking_interactions::HoverCardBridge::default();
        let snapshot = Arc::new(Mutex::new(snapshot));
        let (events, receiver) = mpsc::channel();
        let (sender, actions) = mpsc::channel();
        let controller = Controller { sender, window };
        let input = Input {
            hover: hover.clone(),
            snapshot: Arc::clone(&snapshot),
            events: Arc::new(Mutex::new(receiver)),
            controller: controller.clone(),
            visible,
        };
        #[cfg(test)]
        let desktop = native::test_desktop();
        let thread = thread::Builder::new()
            .name("winui-settings".into())
            .spawn(move || {
                #[cfg(test)]
                native::test_attach(desktop);
                let _activation = match hover::native::ActivationGuard::install() {
                    Ok(guard) => guard,
                    Err(error) => {
                        controller.send(Action::Failed(error.to_string()));
                        return;
                    }
                };
                if let Err(error) = App::run_application::<Shell>(input) {
                    controller.send(Action::Failed(error.to_string()));
                }
            })?;
        Ok(Self {
            hover,
            snapshot,
            events,
            actions,
            thread: Some(thread),
        })
    }
    pub fn hover_card(&self) -> traffic_monitor_rs::ranking_interactions::HoverCardBridge {
        self.hover.clone()
    }

    pub fn publish(&self, snapshot: Snapshot) {
        *self.snapshot.lock().expect("snapshot lock") = snapshot;
    }

    pub fn show(&self) -> bool {
        self.events.send(Event::Show).is_ok()
    }

    pub fn open(&self, feature: dialogs::Feature) {
        let _ = self.events.send(Event::Open(feature));
    }

    pub fn show_general(&self) {
        let _ = self.events.send(Event::Page("general".into()));
        let _ = self.events.send(Event::Show);
    }

    pub fn hide(&self) {
        let _ = self.events.send(Event::Hide);
    }

    pub fn actions(&self) -> Vec<Action> {
        self.actions.try_iter().collect()
    }

    pub fn saved(&self, result: Result<SavedSettings, String>) {
        let _ = self.events.send(Event::Saved(result));
    }
}

impl Drop for ModernUi {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Clone)]
pub(super) struct Input {
    hover: traffic_monitor_rs::ranking_interactions::HoverCardBridge,
    snapshot: Arc<Mutex<Snapshot>>,
    events: Arc<Mutex<mpsc::Receiver<Event>>>,
    controller: Controller,
    visible: bool,
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.snapshot, &other.snapshot) && Arc::ptr_eq(&self.events, &other.events)
    }
}

/// Draft ownership stays with the window; sampling and navigation never rebuild it.
#[derive(Clone)]
struct Draft {
    baseline: DisplaySettings,
    baseline_silent_startup: bool,
    silent_startup: bool,
    baseline_gpu_session: Option<String>,
    baseline_language: Option<LanguageSettings>,
    language: Option<LanguageSettings>,
    language_error: Option<String>,
    items: Vec<MonitorItem>,
    network_unit: NetworkUnit,
    memory_unit: MemoryUnit,
    refresh_ms: Option<f64>,
    cpu_usage_method: CpuUsageMethod,
    gpu: Option<String>,
    gpu_session: Option<String>,
    disk: Option<String>,
    taskbar: Option<traffic_monitor_rs::taskbar_target::TaskbarTargetPreference>,
}

impl Draft {
    fn from_snapshot(snapshot: &Snapshot) -> Self {
        let mut draft = Self::new(&snapshot.display);
        draft.baseline_silent_startup = snapshot.silent_startup;
        draft.silent_startup = snapshot.silent_startup;
        draft.gpu_session.clone_from(&snapshot.gpu_session);
        draft.baseline_gpu_session.clone_from(&snapshot.gpu_session);
        draft.reload_language(snapshot.root.as_deref());
        draft
    }

    fn new(settings: &DisplaySettings) -> Self {
        Self {
            baseline: settings.clone(),
            baseline_silent_startup: false,
            silent_startup: false,
            baseline_gpu_session: None,
            baseline_language: Some(LanguageSettings::default()),
            language: Some(LanguageSettings::default()),
            language_error: None,
            items: settings.items().to_vec(),
            network_unit: settings.network_unit(),
            memory_unit: settings.memory_unit(),
            refresh_ms: Some(f64::from(settings.refresh_ms())),
            cpu_usage_method: settings.cpu_usage_method(),
            gpu: settings.gpu_device().map(str::to_owned),
            gpu_session: None,
            disk: settings.disk_device().map(str::to_owned),
            taskbar: settings.taskbar_target().cloned(),
        }
    }

    fn candidate(&self) -> Result<DisplaySettings, String> {
        let interval = self
            .refresh_ms
            .filter(|v| v.is_finite() && v.fract() == 0.0 && (250.0..=3000.0).contains(v))
            .ok_or_else(|| {
                tr("ui.the_interval_must_be_an_integer_from_250_to_3000_ms").to_owned()
            })?;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "finite integral milliseconds validated above"
        )]
        DisplaySettings::new(
            self.items.clone(),
            self.network_unit,
            self.memory_unit,
            interval as u32,
        )
        .map(|value| {
            value
                .with_cpu_usage_method(self.cpu_usage_method)
                .with_gpu_device(self.gpu.clone())
                .with_disk_device(self.disk.clone())
                .with_taskbar_target(self.taskbar.clone())
        })
    }

    fn dirty(&self) -> bool {
        self.candidate().as_ref() != Ok(&self.baseline)
            || self.silent_startup != self.baseline_silent_startup
            || self.gpu_session != self.baseline_gpu_session
            || self.language != self.baseline_language
    }

    fn reload_language(&mut self, root: Option<&std::path::Path>) {
        match root.map(|root| LanguageStore::new(root).load()).transpose() {
            Ok(language) => {
                self.language = Some(language.unwrap_or_default());
                self.language_error = None;
            }
            Err(error) => {
                self.language = None;
                self.language_error = Some(error.to_string());
            }
        }
        self.baseline_language.clone_from(&self.language);
    }

    fn language_choices(&self) -> Vec<LanguageSettings> {
        let mut choices = vec![
            LanguageSettings::default(),
            LanguageSettings::for_language("zh-CN").expect("built-in language"),
            LanguageSettings::for_language("en-US").expect("built-in language"),
        ];
        // Keep imported tags and their legacy metadata until explicitly replaced by the user.
        for saved in self.baseline_language.iter().chain(&self.language) {
            if let Some(choice) = choices
                .iter_mut()
                .find(|choice| choice.requested() == saved.requested())
            {
                *choice = saved.clone();
            } else {
                choices.push(saved.clone());
            }
        }
        choices
    }

    fn language_change(&self) -> Option<LanguageSettings> {
        (self.language != self.baseline_language)
            .then(|| self.language.clone())
            .flatten()
    }

    fn move_item(&mut self, item: MonitorItem, up: bool) {
        if let Some(index) = self.items.iter().position(|value| *value == item) {
            let destination = if up {
                index.checked_sub(1)
            } else {
                index.checked_add(1).filter(|next| *next < self.items.len())
            };
            if let Some(destination) = destination {
                self.items.swap(index, destination);
            }
        }
    }

    fn set_item(&mut self, item: MonitorItem, selected: bool) {
        if selected && !self.items.contains(&item) {
            self.items.push(item);
        }
        if !selected {
            self.items.retain(|value| *value != item);
        }
    }
}

#[derive(Clone)]
enum Message {
    Poll,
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
    Taskbar(Option<usize>),
    Network(Option<usize>),
    Floating(u16, bool),
    HoverEnabled(RankingTarget, bool),
    Debug(bool),
    Command(u16),
    Apply,
    Revert,
    Hide,
}

struct SettingsWindow {
    page: String,
    snapshot: Snapshot,
    draft: Draft,
    timer: Option<ComponentTimer>,
    status: String,
    error: bool,
    saving: bool,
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
        let snapshot = input.snapshot.lock().expect("snapshot lock").clone();
        Self {
            page: "overview".into(),
            draft: Draft::from_snapshot(&snapshot),
            snapshot,
            timer: Some(context.set_timeout(POLL_INTERVAL, Message::Poll)),
            status: String::new(),
            error: false,
            saving: false,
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
            | Message::Taskbar(None)
            | Message::Network(None) => {}
            Message::Poll => self.poll(context),
            Message::Navigate(Some(tag)) => self.page = tag,
            Message::Item(item, checked) => self.draft.set_item(item, checked),
            Message::MoveItem(item, up) => self.draft.move_item(item, up),
            Message::NetworkUnit(Some(index)) => {
                if let Some(unit) = NetworkUnit::ALL.get(index) {
                    self.draft.network_unit = *unit;
                }
            }
            Message::MemoryUnit(Some(index)) => {
                if let Some(unit) = MemoryUnit::ALL.get(index) {
                    self.draft.memory_unit = *unit;
                }
            }
            Message::Interval(value) => self.draft.refresh_ms = value,
            Message::SilentStartup(enabled) => self.draft.silent_startup = enabled,
            Message::CpuUsageMethod(Some(index)) => {
                if let Some(method) = CpuUsageMethod::ALL.get(index) {
                    self.draft.cpu_usage_method = *method;
                }
            }
            Message::Language(Some(index)) => {
                if let Some(choice) = self.draft.language_choices().get(index) {
                    self.draft.language = Some(choice.clone());
                }
            }
            Message::Gpu(Some(index)) => {
                if let Some(choice) = self.gpu_choices().get(index) {
                    self.draft.gpu.clone_from(&choice.key);
                    self.draft.gpu_session.clone_from(&choice.session);
                }
            }
            Message::Disk(Some(index)) => {
                if let Some(choice) = self.disk_choices().get(index) {
                    self.draft.disk.clone_from(&choice.key);
                }
            }
            Message::Taskbar(Some(index)) => {
                if let Some((preference, _)) = self.snapshot.taskbars.get(index)
                    && *preference != self.draft.taskbar.clone().unwrap_or_default()
                {
                    self.draft.taskbar = Some(preference.clone());
                }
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
            Message::Apply => match self.draft.candidate() {
                Ok(candidate) => {
                    self.saving = true;
                    self.send(
                        context,
                        Action::Save(
                            candidate,
                            self.draft.gpu_session.clone(),
                            self.draft.language_change(),
                            (self.draft.silent_startup != self.draft.baseline_silent_startup)
                                .then_some(self.draft.silent_startup),
                        ),
                    );
                }
                Err(error) => {
                    self.status = error;
                    self.error = true;
                }
            },
            Message::Revert => {
                self.draft = Draft::from_snapshot(&self.snapshot);
                self.status.clear();
                self.error = false;
            }
            Message::Hide => {
                self.send(context, Action::Close);
            }
        }
    }

    fn view(&self, _: &SettingsInput, context: &mut ViewContext<Self>) -> View {
        context.window_visuals(
            WindowVisuals::new()
                .client_size(1060.0, 760.0)
                .constraints(WindowConstraints {
                    min_width: Some(820.0),
                    min_height: Some(580.0),
                    ..Default::default()
                })
                .backdrop(SystemBackdrop::Mica)
                .theme(WindowTheme::System),
        );
        let pages = [
            ("overview", "ui.overview", "\u{e80f}"),
            ("floating", "ui.floating_window", "\u{e737}"),
            ("taskbar", "ui.taskbar", "\u{e7f4}"),
            ("general", "ui.general", "\u{e713}"),
            ("process", "ui.process_monitoring", "\u{e9d9}"),
            ("about", "ui.about_2", "\u{e946}"),
        ];
        let navigation = NavigationView::new()
            .pane_title("TrafficMonitor")
            .pane_display_mode(NavigationViewPaneDisplayMode::Auto)
            .open_pane_length(220.0)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .is_settings_visible(false)
            .always_show_header(false)
            .menu_items(pages.map(|(tag, title, glyph)| {
                NavigationViewItem::new()
                    .tag(tag)
                    .content(tr(title))
                    .icon(Icon::font(glyph))
                    .is_selected(self.page == tag)
                    .into()
            }))
            .on_selected_tag_changed(context.callback(|tag: Option<std::rc::Rc<str>>| {
                Message::Navigate(tag.map(|tag| tag.to_string()))
            }))
            .content(self.page_view(context));
        context.window_frame("TrafficMonitor", navigation)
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
                dialogs::Command::HoverEnabled(target, enabled),
                reply,
            )) {
                self.hover_save = Some(result);
            } else {
                self.error = true;
                self.status = tr("ui.cannot_connect_to_the_desktop_controller").into();
            }
        }
    }

    fn poll(&mut self, context: &ComponentContext<Self>) {
        if let Some(result) = self
            .hover_save
            .as_ref()
            .and_then(|reply| reply.try_recv().ok())
        {
            self.hover_save = None;
            self.error = result.is_err();
            self.status = result.unwrap_or_else(|error| error);
        }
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
                    if !self.draft.dirty() && !self.saving {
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
                Event::Saved(result) => {
                    self.saving = false;
                    match result {
                        Ok((settings, gpu_session, language, silent_startup)) => {
                            self.draft.baseline = settings;
                            self.draft.baseline_gpu_session = gpu_session;
                            if let Some(enabled) = silent_startup {
                                self.draft.baseline_silent_startup = enabled;
                            }
                            self.status = tr("ui.settings_applied_and_saved").into();
                            if let Some(language) = language {
                                self.draft.baseline_language = Some(language);
                                self.draft.language_error = None;
                                self.status.push(' ');
                                self.status.push_str(tr("ui.changes_apply_on_the_next_start_the_current_interface_language_stays_unchanged"));
                            }
                            self.error = false;
                        }
                        Err(error) => {
                            self.status = error;
                            self.error = true;
                        }
                    }
                }
            }
        }
        let snapshot = context
            .input()
            .snapshot
            .lock()
            .expect("snapshot lock")
            .clone();
        if !self.draft.dirty()
            && !self.saving
            && (self.draft.baseline != snapshot.display
                || self.draft.baseline_silent_startup != snapshot.silent_startup
                || self.draft.baseline_gpu_session != snapshot.gpu_session)
        {
            self.draft = Draft::from_snapshot(&snapshot);
        }
        self.snapshot = snapshot;
        self.timer = Some(context.set_timeout(POLL_INTERVAL, Message::Poll));
    }

    fn send(&mut self, context: &ComponentContext<Self>, action: Action) {
        if !context.input().controller.send(action) {
            self.saving = false;
            self.error = true;
            self.status = tr("ui.cannot_connect_to_the_desktop_controller").into();
        }
    }

    fn gpu_choices(&self) -> Vec<DeviceChoice> {
        retained_choices(
            &self.snapshot.gpus,
            self.draft.gpu.as_deref(),
            self.draft.gpu_session.as_deref(),
        )
    }
    fn disk_choices(&self) -> Vec<DeviceChoice> {
        retained_choices(&self.snapshot.disks, self.draft.disk.as_deref(), None)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    fn page_view(&self, context: &ViewContext<Self>) -> View {
        let (title, subtitle, body) = match self.page.as_str() {
            "floating" => (
                "ui.floating_window",
                "ui.keep_the_information_you_need_within_reach",
                self.floating_page(context),
            ),
            "taskbar" => (
                "ui.taskbar",
                "ui.choose_what_appears_on_your_taskbar",
                self.taskbar_page(context),
            ),
            "general" => (
                "ui.general",
                "ui.sampling_devices_and_application_preferences",
                self.general_page(context),
            ),
            "process" => (
                "ui.process_monitoring",
                "ui.see_which_processes_are_using_your_network",
                self.process_page(context),
            ),
            "about" => (
                "ui.about_2",
                "TrafficMonitor for Windows",
                Self::about_page(context),
            ),
            _ => (
                "ui.overview",
                "ui.your_network_and_system_resources_at_a_glance",
                self.overview_page(context),
            ),
        };
        let header = StackPanel::new()
            .spacing(6.0)
            .margin(Thickness::new(0.0, 0.0, 0.0, 24.0))
            .children((
                TextBlock::new()
                    .text(tr(title))
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                caption(tr(subtitle)),
            ));
        let scroller = ScrollViewer::new()
            .automation_id("settings-scroller")
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(
                StackPanel::new()
                    .spacing(16.0)
                    .max_width(1000.0)
                    .margin(Thickness::new(30.0, 24.0, 30.0, 24.0))
                    .children((header, body)),
            );
        let mut footer: Vec<View> = Vec::new();
        if !self.status.is_empty() {
            footer.push(
                InfoBar::new()
                    .is_open(true)
                    .is_closable(false)
                    .severity(if self.error {
                        InfoBarSeverity::Error
                    } else {
                        InfoBarSeverity::Success
                    })
                    .message(&self.status)
                    .into(),
            );
        }
        footer.push(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
                .children((
                    TextBlock::new()
                        .text(tr(if self.saving {
                            "ui.saving"
                        } else if self.draft.dirty() {
                            "ui.unsaved_settings"
                        } else {
                            "ui.settings_saved"
                        }))
                        .opacity(0.65)
                        .vertical_alignment(VerticalAlignment::Center),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content(tr("ui.revert"))
                                .is_enabled(self.draft.dirty() && !self.saving)
                                .on_click(context.message(Message::Revert)),
                            Button::new()
                                .content(tr("ui.apply_and_save"))
                                .automation_id("apply-settings")
                                .style(ButtonStyle::Accent)
                                .is_enabled(self.draft.dirty() && !self.saving)
                                .on_click(context.message(Message::Apply)),
                            Button::new()
                                .content(tr("ui.close"))
                                .on_click(context.message(Message::Hide)),
                        )),
                ))
                .into(),
        );
        Grid::new()
            .rows([GridLength::STAR, GridLength::Auto])
            .children((
                scroller,
                Border::new()
                    .grid_row(1)
                    .padding(Thickness::xy(30.0, 16.0))
                    .background(ThemeBrush::CardBackground)
                    .border_brush(ThemeBrush::CardStroke)
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .content(StackPanel::new().spacing(12.0).children(footer)),
            ))
            .into()
    }

    fn overview_page(&self, context: &ViewContext<Self>) -> View {
        let mut metrics: Vec<View> = self
            .snapshot
            .metrics
            .iter()
            .take(4)
            .enumerate()
            .map(|(index, (label, value))| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_possible_wrap,
                    reason = "four metric cards"
                )]
                card(
                    StackPanel::new().spacing(10.0).children((
                        caption(label),
                        TextBlock::new()
                            .text(value)
                            .font_size(26.0)
                            .font_weight(FontWeight::SEMI_BOLD)
                            .foreground(ThemeBrush::AccentText),
                    )),
                )
                .grid_row(index as i32 / 2)
                .grid_column(index as i32 % 2)
                .into()
            })
            .collect();
        if metrics.is_empty() {
            metrics.push(card(caption(tr("ui.reading_system_resources"))).into());
        }
        let network = ComboBox::new()
            .header(tr("ui.network_connection"))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .items_source(self.snapshot.networks.iter().map(|(_, name)| name.as_str()))
            .selected_index(
                self.snapshot
                    .networks
                    .iter()
                    .position(|(id, _)| *id == self.snapshot.network),
            )
            .on_selection_changed(context.callback(Message::Network));
        StackPanel::new()
            .spacing(20.0)
            .children((
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR])
                    .rows([GridLength::Auto, GridLength::Auto])
                    .column_spacing(12.0)
                    .row_spacing(12.0)
                    .children(metrics),
                card(StackPanel::new().spacing(16.0).children((
                    network,
                    Self::action_row(
                        context,
                        "ui.network_details",
                        "ui.addresses_interface_status_and_connection_information",
                        super::OPEN_NETWORK_DETAILS,
                    ),
                    Self::action_row(
                        context,
                        "ui.history",
                        "ui.view_daily_upload_and_download_totals",
                        super::OPEN_HISTORY,
                    ),
                ))),
            ))
            .into()
    }

    fn floating_page(&self, context: &ViewContext<Self>) -> View {
        use traffic_monitor_rs::floating::{
            FULLSCREEN_FLOATING, LOCK_FLOATING, MOUSE_THROUGH_FLOATING, OPACITY_CHOICES,
            OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING, TOPMOST_FLOATING,
        };
        let s = &self.snapshot.floating;
        StackPanel::new()
            .spacing(20.0)
            .children((
                Self::section(
                    "ui.display_and_interaction",
                    vec![
                        Self::toggle(
                            context,
                            "ui.show_main_window",
                            "ui.show_the_floating_monitor_on_your_desktop",
                            SHOW_FLOATING,
                            s.visible,
                        ),
                        self.hover_toggle(context, RankingTarget::Floating),
                        Self::toggle(
                            context,
                            "ui.always_on_top_4",
                            "ui.keep_above_other_windows",
                            TOPMOST_FLOATING,
                            s.always_on_top,
                        ),
                        Self::toggle(
                            context,
                            "ui.lock_position",
                            "ui.prevent_accidental_movement",
                            LOCK_FLOATING,
                            s.locked,
                        ),
                        Self::toggle(
                            context,
                            "ui.mouse_penetrate",
                            "ui.let_mouse_input_pass_through_the_window",
                            MOUSE_THROUGH_FLOATING,
                            s.click_through,
                        ),
                        Self::toggle(
                            context,
                            "ui.hide_in_full_screen",
                            "ui.hide_while_a_full_screen_application_is_active",
                            FULLSCREEN_FLOATING,
                            s.hide_fullscreen,
                        ),
                    ],
                ),
                Self::section(
                    "ui.appearance",
                    vec![
                        Self::action_row(
                            context,
                            "ui.skins_and_layout",
                            "ui.choose_a_skin_size_and_monitor_layout",
                            super::CHOOSE_SKIN,
                        ),
                        row(
                            "ui.opacity",
                            "ui.adjust_the_floating_window_opacity",
                            ComboBox::new()
                                .width(160.0)
                                .items_source(["100%", "80%", "60%", "40%"])
                                .selected_index(
                                    OPACITY_CHOICES
                                        .iter()
                                        .position(|value| *value == s.opacity.unwrap_or(100)),
                                )
                                .on_selection_changed(context.callback(|index: Option<usize>| {
                                    index.map_or(Message::Ready, |i| {
                                        Message::Command(
                                            OPACITY_FLOATING + u16::try_from(i).unwrap_or(0),
                                        )
                                    })
                                }))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.recover_main_window",
                            "ui.bring_the_window_back_into_view",
                            RECOVER_FLOATING,
                        ),
                    ],
                ),
                caption(tr("ui.switches_on_this_page_take_effect_immediately")),
            ))
            .into()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    fn taskbar_page(&self, context: &ViewContext<Self>) -> View {
        let items: Vec<View> = MonitorItem::ALL
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_possible_wrap,
                    reason = "eleven item cells"
                )]
                CheckBox::new()
                    .automation_id(format!("monitor-item-{index}"))
                    .min_width(0.0)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .content(item.label())
                    .is_checked(self.draft.items.contains(&item))
                    .grid_row(index as i32 / 2)
                    .grid_column(index as i32 % 2)
                    .on_is_checked_changed(
                        context.callback(move |checked| Message::Item(item, checked == Some(true))),
                    )
                    .into()
            })
            .collect();
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(StackPanel::new().spacing(16.0).children((
                    Self::toggle(
                        context,
                        "ui.show_taskbar_window",
                        "ui.show_monitoring_data_directly_on_the_taskbar",
                        traffic_monitor_rs::floating::SHOW_TASKBAR,
                        self.snapshot.floating.taskbar_visible,
                    ),
                    self.hover_toggle(context, RankingTarget::Taskbar),
                ))),
                Self::section(
                    "ui.monitor_items",
                    vec![
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::STAR])
                            .rows([GridLength::Auto; 6])
                            .row_spacing(12.0)
                            .column_spacing(20.0)
                            .children(items)
                            .into(),
                    ],
                ),
                Expander::new()
                    .automation_id("display-order")
                    .header(tr("ui.display_order"))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .content(
                        StackPanel::new().spacing(8.0).children(
                            self.draft
                                .items
                                .iter()
                                .enumerate()
                                .map(|(index, item)| {
                                    let item = *item;
                                    row(
                                        item.label(),
                                        "",
                                        StackPanel::new()
                                            .orientation(Orientation::Horizontal)
                                            .spacing(4.0)
                                            .children((
                                                Button::new()
                                                    .content("↑")
                                                    .style(ButtonStyle::Subtle)
                                                    .automation_name(format!(
                                                        "{} {}",
                                                        tr("ui.move_up"),
                                                        item.label()
                                                    ))
                                                    .is_enabled(index > 0)
                                                    .on_click(
                                                        context
                                                            .message(Message::MoveItem(item, true)),
                                                    ),
                                                Button::new()
                                                    .content("↓")
                                                    .automation_id(format!("move-down-{index}"))
                                                    .style(ButtonStyle::Subtle)
                                                    .automation_name(format!(
                                                        "{} {}",
                                                        tr("ui.move_down"),
                                                        item.label()
                                                    ))
                                                    .is_enabled(index + 1 < self.draft.items.len())
                                                    .on_click(
                                                        context.message(Message::MoveItem(
                                                            item, false,
                                                        )),
                                                    ),
                                            ))
                                            .into(),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        ),
                    ),
                Self::section(
                    "ui.units_and_appearance",
                    vec![
                        row(
                            "ui.display_location",
                            "ui.choose_the_taskbar_for_the_monitor",
                            ComboBox::new()
                                .width(250.0)
                                .items_source(
                                    self.snapshot
                                        .taskbars
                                        .iter()
                                        .map(|(_, label)| label.as_str()),
                                )
                                .selected_index(self.snapshot.taskbars.iter().position(
                                    |(target, _)| {
                                        *target == self.draft.taskbar.clone().unwrap_or_default()
                                    },
                                ))
                                .on_selection_changed(context.callback(Message::Taskbar))
                                .into(),
                        ),
                        row(
                            "ui.speed_unit_2",
                            "ui.choose_bytes_bits_and_automatic_scaling",
                            ComboBox::new()
                                .width(250.0)
                                .items_source(NetworkUnit::ALL.map(NetworkUnit::label))
                                .selected_index(
                                    NetworkUnit::ALL
                                        .iter()
                                        .position(|unit| *unit == self.draft.network_unit),
                                )
                                .on_selection_changed(context.callback(Message::NetworkUnit))
                                .into(),
                        ),
                        row(
                            "ui.memory_unit",
                            "ui.percentage_or_actual_capacity",
                            ComboBox::new()
                                .width(250.0)
                                .items_source(MemoryUnit::ALL.map(MemoryUnit::label))
                                .selected_index(
                                    MemoryUnit::ALL
                                        .iter()
                                        .position(|unit| *unit == self.draft.memory_unit),
                                )
                                .on_selection_changed(context.callback(Message::MemoryUnit))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.taskbar_appearance",
                            "ui.fonts_colors_and_layout",
                            super::OPEN_APPEARANCE,
                        ),
                    ],
                ),
            ))
            .into()
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    fn general_page(&self, context: &ViewContext<Self>) -> View {
        let gpus = self.gpu_choices();
        let disks = self.disk_choices();
        let languages = self.draft.language_choices();
        StackPanel::new()
            .spacing(20.0)
            .children((
                Self::section(
                    "ui.sampling_and_devices",
                    vec![
                        row(
                            "ui.cpu_usage_method",
                            "ui.pdh_cpu_time_fallback",
                            ComboBox::new()
                                .automation_id("cpu-usage-method")
                                .automation_name(tr("ui.cpu_usage_method"))
                                .width(300.0)
                                .items_source(CpuUsageMethod::ALL.map(CpuUsageMethod::label))
                                .selected_index(
                                    CpuUsageMethod::ALL
                                        .iter()
                                        .position(|method| *method == self.draft.cpu_usage_method),
                                )
                                .on_selection_changed(context.callback(Message::CpuUsageMethod))
                                .into(),
                        ),
                        row(
                            "ui.interval",
                            "ui.250_3000_milliseconds",
                            NumberBox::new()
                                .automation_id("refresh-interval")
                                .width(180.0)
                                .minimum(250.0)
                                .maximum(3000.0)
                                .small_change(250.0)
                                .value(self.draft.refresh_ms)
                                .spin_button_placement_mode(
                                    NumberBoxSpinButtonPlacementMode::Inline,
                                )
                                .on_value_changed(context.callback(Message::Interval))
                                .into(),
                        ),
                        row(
                            "GPU",
                            "ui.monitor_all_gpus_or_a_specific_adapter",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(gpus.iter().map(|choice| choice.label.as_str()))
                                .automation_id("gpu-device")
                                .selected_index(gpus.iter().position(|choice| {
                                    choice.key == self.draft.gpu
                                        && choice.session == self.draft.gpu_session
                                }))
                                .on_selection_changed(context.callback(Message::Gpu))
                                .into(),
                        ),
                        row(
                            "ui.disk_2",
                            "ui.monitor_all_physical_disks_or_a_specific_device",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(disks.iter().map(|choice| choice.label.as_str()))
                                .automation_id("disk-device")
                                .selected_index(
                                    disks
                                        .iter()
                                        .position(|choice| choice.key == self.draft.disk),
                                )
                                .on_selection_changed(context.callback(Message::Disk))
                                .into(),
                        ),
                    ],
                ),
                Self::section(
                    "ui.application_preferences",
                    vec![
                        row(
                            "ui.silent_startup",
                            "ui.silent_startup_description",
                            compact_toggle()
                                .automation_id("silent-startup")
                                .automation_name(tr("ui.silent_startup"))
                                .is_on(self.draft.silent_startup)
                                .on_content(tr("ui.on"))
                                .off_content(tr("ui.off"))
                                .on_toggled(context.callback(Message::SilentStartup))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.startup_and_process_monitoring",
                            "ui.sign_in_startup_and_collection_preferences",
                            super::OPEN_LOGIN_SETTINGS,
                        ),
                        Self::action_row(
                            context,
                            "ui.notify",
                            "ui.configure_traffic_and_resource_alerts",
                            super::OPEN_NOTIFICATIONS,
                        ),
                        Self::action_row(
                            context,
                            "ui.shortcuts",
                            "ui.mouse_actions_for_the_main_window_and_taskbar",
                            super::OPEN_SHORTCUTS,
                        ),
                        row(
                            "ui.interface_language",
                            "ui.changes_apply_on_the_next_start_the_current_interface_language_stays_unchanged",
                            StackPanel::new().width(300.0).spacing(8.0).children((
                                ComboBox::new()
                                    .automation_id("interface-language")
                                    .automation_name(tr("ui.interface_language"))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .items_source(languages.iter().map(|language| match language.requested() {
                                        "system" => tr("ui.follow_system"),
                                        "zh-CN" => "简体中文",
                                        "en-US" => "English",
                                        other => other,
                                    }))
                                    .selected_index(languages.iter().position(|choice| Some(choice) == self.draft.language.as_ref()))
                                    .on_selection_changed(context.callback(Message::Language)),
                                InfoBar::new()
                                    .is_open(self.draft.language_error.is_some())
                                    .is_closable(false)
                                    .severity(InfoBarSeverity::Error)
                                    .message(self.draft.language_error.as_deref().unwrap_or("")),
                            )).into(),
                        ),
                    ],
                ),
                Self::section(
                    "ui.diagnostics_2",
                    vec![
                        row(
                            "ui.debug_logging",
                            "ui.record_detailed_diagnostic_information",
                            compact_toggle()
                                .is_on(self.snapshot.debug)
                                .automation_id("debug-logging")
                                .on_content(tr("ui.on"))
                                .off_content(tr("ui.off"))
                                .automation_name(tr("ui.debug_logging"))
                                .on_toggled(context.callback(Message::Debug))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.run_logs",
                            "ui.open_the_diagnostic_folder_for_this_run",
                            super::LOGS_CONTROL,
                        ),
                        Self::action_row(
                            context,
                            "ui.crash_reports",
                            "ui.view_crash_reports_and_dumps",
                            super::CRASHES_CONTROL,
                        ),
                    ],
                ),
            ))
            .into()
    }

    fn process_page(&self, context: &ViewContext<Self>) -> View {
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(
                    StackPanel::new().spacing(12.0).children((
                        TextBlock::new()
                            .text(tr(if self.snapshot.collection {
                                "ui.process_collection_requested"
                            } else {
                                "ui.process_collection_disabled"
                            }))
                            .font_size(20.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        caption(tr("ui.the_collection_service_provides_per_process_rates_traffic_totals_and_connections")),
                        Button::new()
                            .content(tr("ui.manage_collection_service"))
                            .style(ButtonStyle::Accent)
                            .on_click(
                                context.message(Message::Command(crate::service_panel::OPEN)),
                            ),
                    )),
                ),
                Self::section(
                    "ui.view",
                    vec![
                        Self::action_row(
                            context,
                            "ui.live_process_details_2",
                            "ui.view_process_rates_connections_and_historical_totals",
                            super::OPEN_PROCESS_DETAILS,
                        ),
                        Self::action_row(
                            context,
                            "ui.top_5_processes_2",
                            "ui.find_the_processes_currently_using_the_most_bandwidth",
                            super::OPEN_PROCESS_RANKING,
                        ),
                        Self::action_row(
                            context,
                            "ui.ranking_settings",
                            "ui.choose_direction_filters_and_appearance",
                            super::OPEN_RANKING_OPTIONS,
                        ),
                    ],
                ),
                Self::section(
                    "ui.data_and_location",
                    vec![
                        Self::action_row(
                            context,
                            "ui.import_process_history",
                            "ui.import_existing_process_traffic_records",
                            super::OPEN_PROCESS_IMPORT,
                        ),
                        Self::action_row(
                            context,
                            "ui.ip_geolocation_database",
                            "ui.manage_the_location_database_for_connection_addresses",
                            super::OPEN_GEO_DATABASE,
                        ),
                    ],
                ),
            ))
            .into()
    }

    fn about_page(context: &ViewContext<Self>) -> View {
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(
                    StackPanel::new().spacing(12.0).children((
                        TextBlock::new()
                            .text("TrafficMonitor")
                            .font_size(32.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        caption(tr("ui.network_resource_and_process_traffic_monitoring")),
                        TextBlock::new()
                            .text(format!(
                                "{} · {}",
                                env!("CARGO_PKG_VERSION"),
                                traffic_monitor_rs::diagnostics::BUILD_ID
                            ))
                            .font_size(12.0)
                            .opacity(0.65)
                            .text_wrapping(TextWrapping::Wrap),
                    )),
                ),
                Self::section(
                    "ui.help_and_data",
                    vec![
                        Self::action_row(
                            context,
                            "ui.help_2",
                            "ui.explore_features_and_frequently_asked_questions",
                            super::OPEN_HELP,
                        ),
                        Self::action_row(
                            context,
                            "ui.import_original_settings",
                            "ui.migrate_existing_display_preferences",
                            super::OPEN_HOST_SETTINGS_IMPORT,
                        ),
                        Self::action_row(
                            context,
                            "ui.import_traffic_history",
                            "ui.migrate_existing_network_traffic_records",
                            super::OPEN_HISTORY_IMPORT,
                        ),
                    ],
                ),
            ))
            .into()
    }

    fn section(title: &'static str, rows: Vec<View>) -> View {
        StackPanel::new()
            .spacing(10.0)
            .children((
                TextBlock::new()
                    .text(tr(title))
                    .font_size(14.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                card(StackPanel::new().spacing(20.0).children(rows)),
            ))
            .into()
    }

    fn action_row(
        context: &ViewContext<Self>,
        title: &'static str,
        description: &'static str,
        command: u16,
    ) -> View {
        row(
            title,
            description,
            Button::new()
                .content(tr("ui.open"))
                .automation_id(format!("settings-action-{command}"))
                .automation_name(tr(title))
                .on_click(context.message(Message::Command(command)))
                .into(),
        )
    }

    fn hover_toggle(&self, context: &ViewContext<Self>, target: RankingTarget) -> View {
        let (id, enabled) = match target {
            RankingTarget::Floating => (
                "floating-hover-top-five",
                self.snapshot.ranking_settings.floating_tooltip_enabled,
            ),
            RankingTarget::Taskbar => (
                "taskbar-hover-top-five",
                self.snapshot.ranking_settings.taskbar_tooltip_enabled,
            ),
        };
        row(
            "ui.show_top_five_on_hover",
            "ui.hover_card_shows_rates_and_top_five",
            compact_toggle()
                .automation_id(id)
                .automation_name(tr("ui.show_top_five_on_hover"))
                .is_on(enabled)
                .is_enabled(self.hover_save.is_none())
                .on_content(tr("ui.on"))
                .off_content(tr("ui.off"))
                .on_toggled(context.callback(move |value| Message::HoverEnabled(target, value)))
                .into(),
        )
    }

    fn toggle(
        context: &ViewContext<Self>,
        title: &'static str,
        description: &'static str,
        command: u16,
        enabled: bool,
    ) -> View {
        row(
            title,
            description,
            compact_toggle()
                .is_on(enabled)
                .on_content(tr("ui.on"))
                .off_content(tr("ui.off"))
                .automation_name(tr(title))
                .on_toggled(context.callback(move |value| Message::Floating(command, value)))
                .into(),
        )
    }
}

fn retained_choices(
    choices: &[DeviceChoice],
    key: Option<&str>,
    session: Option<&str>,
) -> Vec<DeviceChoice> {
    let mut choices = choices.to_vec();
    if !choices
        .iter()
        .any(|choice| choice.key.as_deref() == key && choice.session.as_deref() == session)
    {
        choices.push(DeviceChoice {
            key: key.map(str::to_owned),
            session: session.map(str::to_owned),
            label: tr("ui.selected_device_unavailable_selection_retained").into(),
        });
    }
    choices
}

fn caption(value: &str) -> TextBlock {
    TextBlock::new()
        .text(value)
        .font_size(13.0)
        .opacity(0.65)
        .text_wrapping(TextWrapping::Wrap)
}

fn card(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(20.0)
        .content(content)
}

fn compact_toggle() -> ToggleSwitch {
    ToggleSwitch::new()
        .min_width(0.0)
        .horizontal_alignment(HorizontalAlignment::Right)
}

fn row(title: &'static str, description: &'static str, control: View) -> View {
    let mut labels: Vec<View> = vec![
        TextBlock::new()
            .text(tr(title))
            .text_wrapping(TextWrapping::Wrap)
            .into(),
    ];
    if !description.is_empty() {
        labels.push(caption(tr(description)).into());
    }
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(20.0)
        .children((
            StackPanel::new()
                .spacing(4.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children(labels),
            Grid::new()
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .children([control]),
        ))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_roundtrip_and_invalid_input_preserve_settings() {
        let original = DisplaySettings::default()
            .with_cpu_usage_method(CpuUsageMethod::Pdh)
            .with_gpu_device(Some("gpu".into()))
            .with_disk_device(Some("disk".into()));
        let mut draft = Draft::new(&original);
        assert_eq!(draft.candidate().unwrap(), original);
        assert!(!draft.dirty());
        draft.refresh_ms = Some(750.0);
        let candidate = draft.candidate().unwrap();
        assert_eq!(candidate.refresh_ms(), 750);
        assert_eq!(candidate.cpu_usage_method(), CpuUsageMethod::Pdh);
        assert_eq!(candidate.gpu_device(), Some("gpu"));
        assert_eq!(candidate.disk_device(), Some("disk"));
        for invalid in [
            None,
            Some(f64::NAN),
            Some(249.0),
            Some(3001.0),
            Some(1000.5),
        ] {
            draft.refresh_ms = invalid;
            assert!(draft.candidate().is_err());
            assert_eq!(draft.baseline, original);
        }
    }

    #[test]
    fn cpu_usage_method_is_a_revertible_unsaved_draft_choice() {
        let original = DisplaySettings::default();
        let mut draft = Draft::new(&original);
        draft.cpu_usage_method = CpuUsageMethod::Pdh;
        assert!(draft.dirty());
        assert_eq!(
            draft.candidate().unwrap().cpu_usage_method(),
            CpuUsageMethod::Pdh
        );
        assert_eq!(draft.baseline, original);
        let reverted = Draft::new(&draft.baseline);
        assert!(!reverted.dirty());
        assert_eq!(
            reverted.candidate().unwrap().cpu_usage_method(),
            CpuUsageMethod::CpuTime
        );
    }

    #[test]
    fn general_settings_retain_imported_language_until_explicitly_saved() {
        let root = std::env::temp_dir().join(format!("tm-inline-language-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = LanguageStore::new(&root);
        for source in ["fr-FR|Français|Translator", "en-US|English|Translator"] {
            let saved = LanguageSettings::from_legacy(source).unwrap();
            store.save(&saved).unwrap();
            let original = std::fs::read(store.path()).unwrap();
            let mut snapshot = super::native_tests::snapshot();
            snapshot.root = Some(root.clone());
            let mut draft = Draft::from_snapshot(&snapshot);
            assert!(!draft.dirty());
            assert_eq!(draft.language, Some(saved.clone()));
            let choices = draft.language_choices();
            assert_eq!(
                choices
                    .iter()
                    .filter(|choice| choice.requested() == saved.requested())
                    .count(),
                1
            );
            assert!(choices.contains(&saved));
            draft.refresh_ms = Some(750.0);
            assert!(draft.dirty());
            assert!(draft.language_change().is_none());
            draft.language = Some(LanguageSettings::default());
            assert_eq!(draft.language_change(), Some(LanguageSettings::default()));
            assert_eq!(std::fs::read(store.path()).unwrap(), original);
            let reverted = Draft::from_snapshot(&snapshot);
            assert!(!reverted.dirty());
            assert_eq!(reverted.language, Some(saved.clone()));
            // An in-flight save acknowledgment can change the baseline after a further edit.
            draft.baseline_language = Some(LanguageSettings::default());
            draft.language = Some(saved.clone());
            assert!(draft.language_choices().contains(&saved));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unreadable_language_does_not_block_other_settings_or_get_silently_replaced() {
        let root =
            std::env::temp_dir().join(format!("tm-inline-language-invalid-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = LanguageStore::new(&root);
        std::fs::write(store.path(), b"invalid language file").unwrap();
        let mut snapshot = super::native_tests::snapshot();
        snapshot.root = Some(root.clone());
        let mut draft = Draft::from_snapshot(&snapshot);
        assert!(draft.language_error.is_some());
        assert!(draft.language.is_none());
        assert!(!draft.dirty());
        draft.refresh_ms = Some(750.0);
        assert!(draft.candidate().is_ok());
        assert!(draft.language_change().is_none());
        draft.language = Some(LanguageSettings::default());
        assert_eq!(draft.language_change(), Some(LanguageSettings::default()));
        assert_eq!(
            std::fs::read(store.path()).unwrap(),
            b"invalid language file"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn item_edits_preserve_order_and_reject_empty_selection() {
        let mut draft = Draft::new(&DisplaySettings::default());
        let original = draft.items.clone();
        draft.set_item(original[0], true);
        assert_eq!(draft.items, original);
        for item in original {
            draft.set_item(item, false);
        }
        assert!(draft.candidate().is_err());
        draft.set_item(MonitorItem::Memory, true);
        draft.set_item(MonitorItem::Upload, true);
        assert_eq!(
            draft.candidate().unwrap().items(),
            &[MonitorItem::Memory, MonitorItem::Upload]
        );
    }

    #[test]
    fn device_inventory_gaps_retain_explicit_session_choice() {
        let automatic = DeviceChoice {
            key: None,
            session: None,
            label: "auto".into(),
        };
        let choices = retained_choices(&[automatic], Some("gpu"), Some("luid"));
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[1].session.as_deref(), Some("luid"));
    }

    #[test]
    fn reordering_and_revert_preserve_explicit_gpu_session_and_taskbar() {
        use traffic_monitor_rs::taskbar_target::TaskbarTargetPreference;
        let mut snapshot = super::native_tests::snapshot();
        snapshot.display = snapshot
            .display
            .with_gpu_device(Some("duplicate-gpu".into()))
            .with_taskbar_target(Some(TaskbarTargetPreference::Device(
                "missing-monitor".into(),
            )));
        snapshot.gpu_session = Some("session-luid".into());
        let mut draft = Draft::from_snapshot(&snapshot);
        assert!(!draft.dirty());
        let first = draft.items[0];
        let second = draft.items[1];
        draft.move_item(first, true);
        assert!(!draft.dirty());
        draft.move_item(second, true);
        assert_eq!(draft.items[0], second);
        assert!(draft.dirty());
        draft.refresh_ms = Some(750.0);
        assert_eq!(
            draft.candidate().unwrap().taskbar_target(),
            snapshot.display.taskbar_target()
        );
        assert_eq!(draft.gpu_session, snapshot.gpu_session);
        let reverted = Draft::from_snapshot(&snapshot);
        assert!(!reverted.dirty());
        assert_eq!(reverted.gpu_session.as_deref(), Some("session-luid"));
    }
}
