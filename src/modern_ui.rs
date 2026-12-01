//! `WinUI` settings on its STA thread. Only owned Rust values cross the controller boundary.
use std::{
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    floating::FloatingSettings,
    localization::text as tr,
    monitor::NetworkSelection,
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
pub(super) struct Snapshot {
    pub display: DisplaySettings,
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
    Dialog(dialogs::Command, dialogs::Reply),
    Close,
    Save(DisplaySettings, Option<String>),
    Network(NetworkSelection),
    Floating(u16, bool),
    Debug(bool),
    Command(u16),
    Failed(String),
}

enum Event {
    Open(dialogs::Feature),
    Show,
    Hide,
    Saved(Result<(DisplaySettings, Option<String>), String>),
    Stop,
    #[cfg(test)]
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
    snapshot: Arc<Mutex<Snapshot>>,
    events: mpsc::Sender<Event>,
    actions: mpsc::Receiver<Action>,
    thread: Option<JoinHandle<()>>,
}

impl ModernUi {
    pub fn start(snapshot: Snapshot, window: isize, visible: bool) -> std::io::Result<Self> {
        let snapshot = Arc::new(Mutex::new(snapshot));
        let (events, receiver) = mpsc::channel();
        let (sender, actions) = mpsc::channel();
        let controller = Controller { sender, window };
        let input = Input {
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
                if let Err(error) = App::run_application::<Shell>(input) {
                    controller.send(Action::Failed(error.to_string()));
                }
            })?;
        Ok(Self {
            snapshot,
            events,
            actions,
            thread: Some(thread),
        })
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

    pub fn hide(&self) {
        let _ = self.events.send(Event::Hide);
    }

    pub fn actions(&self) -> Vec<Action> {
        self.actions.try_iter().collect()
    }

    pub fn saved(&self, result: Result<(DisplaySettings, Option<String>), String>) {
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
    baseline_gpu_session: Option<String>,
    items: Vec<MonitorItem>,
    network_unit: NetworkUnit,
    memory_unit: MemoryUnit,
    refresh_ms: Option<f64>,
    gpu: Option<String>,
    gpu_session: Option<String>,
    disk: Option<String>,
    taskbar: Option<traffic_monitor_rs::taskbar_target::TaskbarTargetPreference>,
}

impl Draft {
    fn from_snapshot(snapshot: &Snapshot) -> Self {
        let mut draft = Self::new(&snapshot.display);
        draft.gpu_session.clone_from(&snapshot.gpu_session);
        draft.baseline_gpu_session.clone_from(&snapshot.gpu_session);
        draft
    }

    fn new(settings: &DisplaySettings) -> Self {
        Self {
            baseline: settings.clone(),
            baseline_gpu_session: None,
            items: settings.items().to_vec(),
            network_unit: settings.network_unit(),
            memory_unit: settings.memory_unit(),
            refresh_ms: Some(f64::from(settings.refresh_ms())),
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
            .ok_or_else(|| tr("刷新间隔必须为 250–3000 毫秒的整数。").to_owned())?;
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
                .with_gpu_device(self.gpu.clone())
                .with_disk_device(self.disk.clone())
                .with_taskbar_target(self.taskbar.clone())
        })
    }

    fn dirty(&self) -> bool {
        self.candidate().as_ref() != Ok(&self.baseline)
            || self.gpu_session != self.baseline_gpu_session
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
    Gpu(Option<usize>),
    Disk(Option<usize>),
    Taskbar(Option<usize>),
    Network(Option<usize>),
    Floating(u16, bool),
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
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Ready
            | Message::Navigate(None)
            | Message::NetworkUnit(None)
            | Message::MemoryUnit(None)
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
            Message::Debug(enabled) => self.send(context, Action::Debug(enabled)),
            Message::Command(command) => self.send(context, Action::Command(command)),
            Message::Apply => match self.draft.candidate() {
                Ok(candidate) => {
                    self.saving = true;
                    self.send(
                        context,
                        Action::Save(candidate, self.draft.gpu_session.clone()),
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
            ("overview", "概览", "\u{e80f}"),
            ("floating", "主窗口", "\u{e737}"),
            ("taskbar", "任务栏", "\u{e7f4}"),
            ("general", "常规", "\u{e713}"),
            ("process", "进程监控", "\u{e9d9}"),
            ("about", "关于", "\u{e946}"),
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
    fn poll(&mut self, context: &ComponentContext<Self>) {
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
                #[cfg(test)]
                Event::Page(page) => self.page = page,
                Event::Saved(result) => {
                    self.saving = false;
                    match result {
                        Ok((settings, gpu_session)) => {
                            self.draft.baseline = settings;
                            self.draft.baseline_gpu_session = gpu_session;
                            self.status = tr("已应用并保存。").into();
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
            self.status = tr("无法连接桌面控制器。").into();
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
                "主窗口",
                "让需要的信息始终触手可及。",
                self.floating_page(context),
            ),
            "taskbar" => (
                "任务栏",
                "选择监控项，按你的习惯显示。",
                self.taskbar_page(context),
            ),
            "general" => ("常规", "采样、设备与应用偏好。", self.general_page(context)),
            "process" => (
                "进程监控",
                "查看哪些进程正在使用网络。",
                self.process_page(context),
            ),
            "about" => (
                "关于",
                "TrafficMonitor for Windows",
                Self::about_page(context),
            ),
            _ => (
                "概览",
                "网络与系统资源，一目了然。",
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
                            "正在保存…"
                        } else if self.draft.dirty() {
                            "有未保存的显示设置"
                        } else {
                            "显示设置已保存"
                        }))
                        .opacity(0.65)
                        .vertical_alignment(VerticalAlignment::Center),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content(tr("还原"))
                                .is_enabled(self.draft.dirty() && !self.saving)
                                .on_click(context.message(Message::Revert)),
                            Button::new()
                                .content(tr("应用并保存"))
                                .automation_id("apply-settings")
                                .style(ButtonStyle::Accent)
                                .is_enabled(self.draft.dirty() && !self.saving)
                                .on_click(context.message(Message::Apply)),
                            Button::new()
                                .content(tr("关闭"))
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
            metrics.push(card(caption(tr("正在读取系统资源…"))).into());
        }
        let network = ComboBox::new()
            .header(tr("网络连接"))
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
                        "网络详细信息",
                        "地址、接口状态与连接信息",
                        super::OPEN_NETWORK_DETAILS,
                    ),
                    Self::action_row(
                        context,
                        "历史流量",
                        "按日期查看上传与下载累计",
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
                    "显示与交互",
                    vec![
                        Self::toggle(
                            context,
                            "显示主窗口",
                            "在桌面上显示悬浮监控窗口",
                            SHOW_FLOATING,
                            s.visible,
                        ),
                        Self::toggle(
                            context,
                            "始终置顶",
                            "保持在其他窗口上方",
                            TOPMOST_FLOATING,
                            s.always_on_top,
                        ),
                        Self::toggle(
                            context,
                            "锁定位置",
                            "避免拖动时意外移动",
                            LOCK_FLOATING,
                            s.locked,
                        ),
                        Self::toggle(
                            context,
                            "鼠标穿透",
                            "鼠标可以操作窗口下方的内容",
                            MOUSE_THROUGH_FLOATING,
                            s.click_through,
                        ),
                        Self::toggle(
                            context,
                            "全屏时隐藏",
                            "全屏应用运行时隐藏主窗口",
                            FULLSCREEN_FLOATING,
                            s.hide_fullscreen,
                        ),
                    ],
                ),
                Self::section(
                    "外观",
                    vec![
                        Self::action_row(
                            context,
                            "皮肤与布局",
                            "选择皮肤、尺寸和监控项目布局",
                            super::CHOOSE_SKIN,
                        ),
                        row(
                            "不透明度",
                            "调整悬浮窗口的透明程度",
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
                            "找回主窗口",
                            "将窗口恢复到可见位置",
                            RECOVER_FLOATING,
                        ),
                    ],
                ),
                caption(tr("本页开关立即生效。")),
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
                card(Self::toggle(
                    context,
                    "显示任务栏窗口",
                    "在任务栏中直接查看监控数据",
                    traffic_monitor_rs::floating::SHOW_TASKBAR,
                    self.snapshot.floating.taskbar_visible,
                )),
                Self::section(
                    "监控项",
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
                    .header(tr("显示顺序"))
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
                                                        tr("上移"),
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
                                                        tr("下移"),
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
                    "单位与外观",
                    vec![
                        row(
                            "显示位置",
                            "选择承载监控区域的任务栏",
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
                            "网速单位",
                            "选择字节或比特，以及自动换算方式",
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
                            "内存单位",
                            "使用率或实际容量",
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
                            "任务栏外观",
                            "字体、颜色与布局",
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
        StackPanel::new()
            .spacing(20.0)
            .children((
                Self::section(
                    "采样与设备",
                    vec![
                        row(
                            "刷新间隔",
                            "250–3000 毫秒",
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
                            "自动汇总或指定显卡",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(gpus.iter().map(|choice| choice.label.as_str()))
                                .selected_index(gpus.iter().position(|choice| {
                                    choice.key == self.draft.gpu
                                        && choice.session == self.draft.gpu_session
                                }))
                                .on_selection_changed(context.callback(Message::Gpu))
                                .into(),
                        ),
                        row(
                            "磁盘",
                            "全部物理磁盘或指定设备",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(disks.iter().map(|choice| choice.label.as_str()))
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
                    "应用偏好",
                    vec![
                        Self::action_row(
                            context,
                            "启动与进程监控",
                            "登录启动和采集偏好",
                            super::OPEN_LOGIN_SETTINGS,
                        ),
                        Self::action_row(
                            context,
                            "通知",
                            "设置流量与资源使用提醒",
                            super::OPEN_NOTIFICATIONS,
                        ),
                        Self::action_row(
                            context,
                            "快捷操作",
                            "主窗口和任务栏的鼠标操作",
                            super::OPEN_SHORTCUTS,
                        ),
                        Self::action_row(context, "语言", "选择应用显示语言", super::OPEN_LANGUAGE),
                    ],
                ),
                Self::section(
                    "诊断",
                    vec![
                        row(
                            "调试日志",
                            "记录更详细的诊断信息",
                            ToggleSwitch::new()
                                .is_on(self.snapshot.debug)
                                .on_content(tr("开"))
                                .off_content(tr("关"))
                                .automation_name(tr("调试日志"))
                                .on_toggled(context.callback(Message::Debug))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "运行日志",
                            "打开本次运行的诊断目录",
                            super::LOGS_CONTROL,
                        ),
                        Self::action_row(
                            context,
                            "崩溃记录",
                            "查看异常报告与转储",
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
                                "进程采集已请求"
                            } else {
                                "进程采集未启用"
                            }))
                            .font_size(20.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        caption(tr("采集服务提供按进程的网速、累计流量和连接信息。")),
                        Button::new()
                            .content(tr("管理采集服务"))
                            .style(ButtonStyle::Accent)
                            .on_click(
                                context.message(Message::Command(crate::service_panel::OPEN)),
                            ),
                    )),
                ),
                Self::section(
                    "查看",
                    vec![
                        Self::action_row(
                            context,
                            "实时进程详情",
                            "查看进程速率、连接和历史累计",
                            super::OPEN_PROCESS_DETAILS,
                        ),
                        Self::action_row(
                            context,
                            "Top 5 进程排行",
                            "快速找到当前使用网络最多的进程",
                            super::OPEN_PROCESS_RANKING,
                        ),
                        Self::action_row(
                            context,
                            "排行设置",
                            "选择方向、筛选条件和显示外观",
                            super::OPEN_RANKING_OPTIONS,
                        ),
                    ],
                ),
                Self::section(
                    "数据与位置",
                    vec![
                        Self::action_row(
                            context,
                            "导入进程历史",
                            "导入已有的进程流量记录",
                            super::OPEN_PROCESS_IMPORT,
                        ),
                        Self::action_row(
                            context,
                            "IP 地理数据库",
                            "管理连接地址的位置数据库",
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
                        caption(tr("网络、资源与进程流量监控")),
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
                    "帮助与数据",
                    vec![
                        Self::action_row(
                            context,
                            "使用帮助",
                            "了解应用功能和常见问题",
                            super::OPEN_HELP,
                        ),
                        Self::action_row(
                            context,
                            "导入原版设置",
                            "迁移已有的显示偏好",
                            super::OPEN_HOST_SETTINGS_IMPORT,
                        ),
                        Self::action_row(
                            context,
                            "导入历史流量",
                            "迁移已有的网络流量记录",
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
                .content(tr("打开"))
                .automation_name(tr(title))
                .on_click(context.message(Message::Command(command)))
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
            ToggleSwitch::new()
                .is_on(enabled)
                .on_content(tr("开"))
                .off_content(tr("关"))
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
            label: tr("所选设备暂不可用（保留选择）").into(),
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
            .with_gpu_device(Some("gpu".into()))
            .with_disk_device(Some("disk".into()));
        let mut draft = Draft::new(&original);
        assert_eq!(draft.candidate().unwrap(), original);
        assert!(!draft.dirty());
        draft.refresh_ms = Some(750.0);
        let candidate = draft.candidate().unwrap();
        assert_eq!(candidate.refresh_ms(), 750);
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
