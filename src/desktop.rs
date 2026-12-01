//! UI-thread owner of the native desktop window and notification icon.
#![allow(unsafe_code, reason = "audited native Win32 UI resource owner")]
#![deny(unsafe_op_in_unsafe_fn)]

pub(crate) use metric_label::update as update_metric_label;
pub(crate) use traffic_monitor_rs::native_metric_label as metric_label;

use crate::geolocation_settings_window::{GeoDatabaseWindow, OPEN_GEO_DATABASE};
use crate::help_window::{HelpWindow, OPEN_HELP};
use crate::history_import_window::{
    HistoryImportWindow, OPEN_HISTORY_IMPORT, PREVIEW_HISTORY_IMPORT,
};
use crate::history_window::{HistoryWindow, OPEN_HISTORY};
use crate::host_settings_window::{
    HostSettingsWindow, OPEN_HOST_SETTINGS_IMPORT, PREVIEW_HOST_SETTINGS_IMPORT,
};
use crate::language_window::{LanguageWindow, OPEN_LANGUAGE};
use crate::login_window::{
    APPLY_LOGIN_SETTINGS, DISABLE_COLLECTION, ENABLE_COLLECTION, LoginWindow, OPEN_LOGIN_SETTINGS,
};
use crate::network_details_window::{NetworkDetailsWindow, OPEN_NETWORK_DETAILS};
use crate::notification_window::{NotificationWindow, OPEN_NOTIFICATIONS};
use crate::process_details_window::{OPEN_PROCESS_DETAILS, ProcessDetailsWindow};
use crate::process_import_window::{
    CANCEL_PROCESS_IMPORT, OPEN_PROCESS_IMPORT, PREVIEW_PROCESS_IMPORT, ProcessImportWindow,
};
use crate::process_ranking_window::{
    APPLY_PROCESS_THEME, OPEN_PROCESS_RANKING, OPEN_RANKING_OPTIONS, ProcessRankingWindow,
};
use crate::settings_controls::{APPLY_DISPLAY_SETTINGS, SettingsControls};
#[path = "desktop_modern.rs"]
mod modern_backend;
#[path = "modern_ui.rs"]
mod modern_ui;
#[path = "desktop_options.rs"]
mod options;
use crate::shortcut_window::{APPLY_FLOATING, APPLY_TASKBAR, OPEN_SHORTCUTS, ShortcutWindow};
#[path = "taskbar_appearance_window.rs"]
mod taskbar_appearance_window;
use crate::skin_window::{APPLY_SKIN, SkinWindow};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    fmt::Write as _,
    mem::size_of,
    rc::Rc,
};
use taskbar_appearance_window::{APPEARANCE_CHANGED, AppearanceWindow, OPEN_APPEARANCE};
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    crashes::{self, CrashConfig},
    diagnostics::{BUILD_ID, Event, Level},
    display_settings::{DisplayContent, DisplaySettings, SettingsStore},
    floating::{
        ALLOW_OUTSIDE_FLOATING, FLOATING_CHANGED, FULLSCREEN_FLOATING, FloatingSettingsStore,
        FloatingWindow, LOCK_FLOATING, MOUSE_THROUGH_FLOATING, OPACITY_CHOICES, OPACITY_FLOATING,
        RECOVER_FLOATING, SHOW_FLOATING, SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    history::LocalDate,
    host_settings::HostSettingsStore,
    host_shortcuts::{self, ExistingWindow, Host as ShortcutHost, ShortcutStore, ShortcutTargets},
    localization::{self, LanguageSession, LanguageStore},
    login::{LoginSettings, LoginStartup},
    monitor::{BaseSnapshot, MemoryReading, MonitorWorker, NetworkSelection, Reading},
    notifications::Notification,
    process_monitor::{CollectionStopReason, Direction},
    process_ranking::{ProcessRanking, ProcessRankingSettings},
    skins::{
        CHOOSE_SKIN, LARGE_SKIN, LegacySkin, RESET_SKIN, SkinSettings, SkinSettingsStore,
        SkinThemeSettings, SkinThemeStore,
    },
    taskbar::{
        ReconcileOutcome, TASKBAR_MENU_MESSAGE, TASKBAR_OPEN_MESSAGE, TASKBAR_PROCESS_MESSAGE,
        TaskbarDisplay,
    },
    taskbar_appearance::{Appearance, AppearanceStore, ThemeState},
    tray::{
        RecoveryAccess, TrayOperation, TrayRegistration, TraySettings, TrayStore, native::TrayIcons,
    },
    updates::UpdateStatus,
    user_data::{RunLog, UserData},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        System::{
            LibraryLoader::GetModuleHandleW,
            SystemInformation::{GetVersionExW, OSVERSIONINFOW},
        },
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4,
                NOTIFYICONDATAW, Shell_NotifyIconW, ShellExecuteW,
            },
            WindowsAndMessaging::{
                AppendMenuW, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL,
                CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CREATESTRUCTW,
                CW_USEDEFAULT, CreatePopupMenu, DefWindowProcW, DestroyMenu, DestroyWindow,
                DispatchMessageW, ES_AUTOHSCROLL, ES_READONLY, GWLP_USERDATA, GetCursorPos,
                GetMessageW, GetWindowLongPtrW, HICON, HMENU, IDC_ARROW, IDI_APPLICATION,
                IsDialogMessageW, IsWindow, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW,
                MB_ICONERROR, MB_OK, MF_POPUP, MF_STRING, MSG, MessageBoxW, PostMessageW,
                PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_HIDE, SW_RESTORE,
                SW_SHOWNORMAL, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
                ShowWindow, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY,
                WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_NCCREATE, WM_NCDESTROY, WM_NULL,
                WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_THEMECHANGED, WM_TIMER,
                WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

const CLASS_NAME: PCWSTR = w!("TrafficMonitorRs.Desktop.v1");
const TITLE: PCWSTR = w!("TrafficMonitor Rust");
const MEMORY_LABEL: i32 = 1001;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const MODERN_MESSAGE: u32 = WM_APP + 75;
const TRAY_ID: u32 = 1;
const OPEN_COMMAND: u16 = 40001;
const EXIT_COMMAND: u16 = 40002;
const DEBUG_CONTROL: u16 = 1003;
const LOGS_CONTROL: u16 = 1004;
const CRASHES_CONTROL: u16 = 1300;
const SAMPLE_TIMER: usize = 1;
const TASKBAR_TIMER: usize = 2;
const RANKING_TIMER: usize = 3;
const PROCESS_DATA_TIMER: usize = 4;
const CONNECTION_CHOICE: u16 = 1200;
const TRAY_SETTINGS: u16 = 43500;
const TRAY_AUTO: u16 = 43501;
const TRAY_SHOW: u16 = 43502;
const TRAY_ICON_FIRST: u16 = 43510;
const TRAY_ICON_LAST: u16 = 43515;
const OPEN_TASK_MANAGER: u16 = 45104;

pub(crate) struct PopupMenu(pub(crate) HMENU);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        // SAFETY: this menu is owned by the UI thread and is no longer displayed.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

pub(crate) fn create_tray_menu(parent: HMENU) -> windows::core::Result<HMENU> {
    // SAFETY: the fixed submenu is created on the calling UI thread, with strings copied by Win32.
    let tray_owner = PopupMenu(unsafe { CreatePopupMenu()? });
    let tray_menu = tray_owner.0;
    // SAFETY: the temporary menu is owned here and each string survives its synchronous copy;
    // Win32 rejects an invalid parent before transferring any submenu ownership.
    unsafe {
        for (command, label) in [
            (TRAY_ICON_FIRST, "ui.default_tray_icon_white"),
            (TRAY_ICON_FIRST + 1, "ui.tray_icon_1_white"),
            (TRAY_ICON_FIRST + 2, "ui.tray_icon_2_blue"),
            (TRAY_ICON_FIRST + 3, "ui.tray_icon_3_application_icon"),
            (TRAY_ICON_FIRST + 4, "ui.tray_icon_4_black"),
            (TRAY_ICON_FIRST + 5, "ui.tray_icon_5_black"),
            (TRAY_AUTO, "ui.adapt_tray_icon_to_system_theme"),
            (TRAY_SHOW, "ui.show_tray_icon"),
        ] {
            let label = wide(localization::text(label));
            AppendMenuW(
                tray_menu,
                MF_STRING,
                usize::from(command),
                PCWSTR(label.as_ptr()),
            )?;
        }
        AppendMenuW(
            parent,
            MF_POPUP,
            tray_menu.0 as usize,
            PCWSTR(wide(localization::text("ui.tray_icon_settings")).as_ptr()),
        )?;
    }
    // Successful attachment transfers submenu destruction to the parent. Until then every `?`
    // retains this guard, including a failed item insertion or failed parent attachment.
    std::mem::forget(tray_owner);
    Ok(tray_menu)
}

fn append_menu_items(menu: HMENU, items: &[(u16, &'static str)]) -> windows::core::Result<()> {
    for &(command, text) in items {
        let text = wide(localization::text(text));
        // SAFETY: the caller owns this live menu; Win32 copies the label synchronously.
        unsafe {
            AppendMenuW(menu, MF_STRING, usize::from(command), PCWSTR(text.as_ptr()))?;
        }
    }
    Ok(())
}

fn append_menu_group(
    parent: HMENU,
    text: &'static str,
    items: &[(u16, &'static str)],
) -> windows::core::Result<HMENU> {
    // SAFETY: the menu and all children are owned by the current UI thread.
    let group = PopupMenu(unsafe { CreatePopupMenu()? });
    append_menu_items(group.0, items)?;
    let text = wide(localization::text(text));
    // SAFETY: attachment transfers the child menu to parent only on success.
    unsafe {
        AppendMenuW(parent, MF_POPUP, group.0.0 as usize, PCWSTR(text.as_ptr()))?;
    }
    let handle = group.0;
    std::mem::forget(group);
    Ok(handle)
}

pub(crate) fn create_desktop_menu() -> windows::core::Result<(PopupMenu, HMENU)> {
    // SAFETY: construction and ownership transfer stay on the UI thread.
    let menu = PopupMenu(unsafe { CreatePopupMenu()? });
    append_menu_items(
        menu.0,
        &[
            (OPEN_NETWORK_DETAILS, "ui.connection_details"),
            (OPEN_HISTORY, "ui.traffic_history"),
        ],
    )?;
    append_menu_group(
        menu.0,
        "ui.process_monitoring",
        &[
            (OPEN_PROCESS_DETAILS, "ui.live_process_details"),
            (OPEN_PROCESS_RANKING, "ui.top_5_processes"),
            (
                OPEN_RANKING_OPTIONS,
                "ui.ranking_and_transparent_area_options",
            ),
            (crate::service_panel::OPEN, "可选采集服务…"),
        ],
    )?;
    // SAFETY: separators carry no command or borrowed data.
    unsafe {
        AppendMenuW(
            menu.0,
            windows::Win32::UI::WindowsAndMessaging::MF_SEPARATOR,
            0,
            None,
        )?;
    }
    append_menu_items(
        menu.0,
        &[
            (SHOW_FLOATING, "ui.show_main_window"),
            (SHOW_TASKBAR, "ui.show_taskbar_window"),
        ],
    )?;
    let floating = append_menu_group(
        menu.0,
        "ui.floating_window",
        &[
            (TOPMOST_FLOATING, "ui.always_on_top"),
            (MOUSE_THROUGH_FLOATING, "ui.mouse_penetrate"),
            (LOCK_FLOATING, "ui.lock_position"),
            (FULLSCREEN_FLOATING, "ui.hide_in_full_screen"),
        ],
    )?;
    append_menu_group(
        floating,
        "ui.opacity",
        &[
            (OPACITY_FLOATING, "100%"),
            (OPACITY_FLOATING + 1, "80%"),
            (OPACITY_FLOATING + 2, "60%"),
            (OPACITY_FLOATING + 3, "40%"),
        ],
    )?;
    append_menu_items(
        floating,
        &[
            (ALLOW_OUTSIDE_FLOATING, "ui.allow_outside_screen_bounds"),
            (RECOVER_FLOATING, "ui.restore_position_and_mouse_access"),
        ],
    )?;
    let other = append_menu_group(
        menu.0,
        "ui.other_functions",
        &[
            (CHOOSE_SKIN, "ui.change_skin"),
            (LARGE_SKIN, "切换皮肤大小布局"),
            (OPEN_NOTIFICATIONS, "ui.traffic_and_memory_reminders"),
        ],
    )?;
    let tray = create_tray_menu(other)?;
    append_menu_items(menu.0, &[(OPEN_COMMAND, "ui.options")])?;
    append_menu_group(
        menu.0,
        "ui.tools",
        &[
            (OPEN_TASK_MANAGER, "ui.task_manager"),
            (OPEN_HOST_SETTINGS_IMPORT, "导入原版配置…"),
            (OPEN_HISTORY_IMPORT, "导入原版历史流量…"),
            (OPEN_PROCESS_IMPORT, "导入进程监控设置与历史…"),
            (OPEN_GEO_DATABASE, "ui.geolocation_databases"),
            (LOGS_CONTROL, "ui.open_log_folder"),
            (CRASHES_CONTROL, "ui.run_and_crash_records"),
        ],
    )?;
    append_menu_items(menu.0, &[(OPEN_HELP, "ui.help_and_version_2")])?;
    // SAFETY: the parent owns all attached submenus and the final separator.
    unsafe {
        AppendMenuW(
            menu.0,
            windows::Win32::UI::WindowsAndMessaging::MF_SEPARATOR,
            0,
            None,
        )?;
    }
    append_menu_items(menu.0, &[(EXIT_COMMAND, "退出")])?;
    Ok((menu, tray))
}

struct DesktopWindow(HWND);

impl Drop for DesktopWindow {
    fn drop(&mut self) {
        // SAFETY: the boxed state outlives this wrapper. Join WinUI even on an early-return path,
        // before the controller HWND that receives its value-only messages can be destroyed.
        let pointer = unsafe { GetWindowLongPtrW(self.0, GWLP_USERDATA) } as *const WindowState;
        if let Some(state) = unsafe { pointer.as_ref() } {
            state.modern_ui.borrow_mut().take();
        }
        // SAFETY: the wrapper only holds this thread's created window; it is destroyed once.
        unsafe {
            if IsWindow(Some(self.0)).as_bool() {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

struct WindowState {
    modern_ui: RefCell<Option<modern_ui::ModernUi>>,
    modern_history_import: RefCell<Option<modern_ui::dialogs::Reply>>,
    modern_details_settings:
        RefCell<Option<traffic_monitor_rs::process_details::ProcessDetailsSettings>>,
    modern_process_import: RefCell<Option<modern_backend::ProcessJob>>,
    exit_after_import: Cell<bool>,
    shortcut_window: RefCell<Option<ShortcutWindow>>,
    skin_window: RefCell<Option<SkinWindow>>,
    skin_store: SkinSettingsStore,
    skin_settings: RefCell<SkinSettings>,
    skin_theme: RefCell<SkinThemeSettings>,
    skin_theme_store: SkinThemeStore,
    process_ranking: RefCell<Option<Rc<ProcessRankingWindow>>>,
    process_ranking_model: Rc<RefCell<ProcessRanking>>,
    process_ranking_preferences: Rc<RefCell<ProcessRankingSettings>>,
    process_ranking_revision: Cell<u64>,
    process_details: RefCell<Option<Rc<ProcessDetailsWindow>>>,
    geo_database_window: RefCell<Option<Rc<GeoDatabaseWindow>>>,
    geo_updates: Rc<RefCell<Option<traffic_monitor_rs::geolocation::update::GeoUpdateManager>>>,
    geo_last_status: RefCell<Option<traffic_monitor_rs::geolocation::update::GeoUpdateStatus>>,
    process_details_model: Rc<RefCell<traffic_monitor_rs::process_details::ProcessDetailsModel>>,
    process_details_revision: Cell<u64>,
    process_monitor: traffic_monitor_rs::process_monitor::ProcessMonitorController,
    login_window: RefCell<Option<LoginWindow>>,
    language_window: RefCell<Option<LanguageWindow>>,
    login_settings: Cell<LoginSettings>,
    data_root: std::path::PathBuf,
    ending: Cell<bool>,
    process_base_selection: Cell<NetworkSelection>,
    floating: RefCell<Option<FloatingWindow>>,
    floating_store: FloatingSettingsStore,
    // Defaults/DPI bookkeeping must not turn a failed retained activation into a native choice.
    floating_activation_pending: Cell<bool>,
    notifications: RefCell<Option<NotificationWindow>>,
    history_import: RefCell<Option<HistoryImportWindow>>,
    process_import: RefCell<Option<ProcessImportWindow>>,
    host_settings_import: RefCell<Option<HostSettingsWindow>>,
    host_settings_store: HostSettingsStore,
    display_settings: RefCell<DisplaySettings>,
    taskbar_appearance: Rc<RefCell<Appearance>>,
    appearance_window: RefCell<Option<AppearanceWindow>>,
    snapshot_publication: Cell<Option<std::time::Instant>>,
    display_observation: Cell<u64>,
    settings_store: SettingsStore,
    settings_controls: RefCell<Option<SettingsControls>>,
    options: RefCell<Option<options::Options>>,
    settings_status: String,
    history: RefCell<Option<HistoryWindow>>,
    history_error: RefCell<Option<String>>,
    help: RefCell<Option<HelpWindow>>,
    network_details: RefCell<Option<NetworkDetailsWindow>>,
    run_log: Rc<RefCell<RunLog>>,
    debug_checkbox: Cell<HWND>,
    memory_label: Cell<HWND>,
    memory_reading: Cell<MemoryReading>,
    monitor: MonitorWorker,
    snapshot: RefCell<Option<BaseSnapshot>>,
    connection_choice: Cell<HWND>,
    connection_items: RefCell<Vec<(NetworkSelection, String)>>,
    metric_labels: Cell<[HWND; 4]>,
    tray: Cell<TrayRegistration>,
    tray_settings: Cell<TraySettings>,
    tray_icons: Option<TrayIcons>,
    tray_menu: HMENU,
    tray_error: RefCell<Option<String>>,
    shell_revision: Cell<u64>,
    failure: RefCell<Option<String>>,
    popup: HMENU,
    icon: HICON,
    taskbar_created: u32,
    taskbar: RefCell<Option<TaskbarDisplay>>,
    taskbar_result: RefCell<String>,
    taskbar_unavailable_since: Cell<Option<std::time::Instant>>,
}

struct DesktopShortcutTargets<'a> {
    state: &'a WindowState,
    hwnd: HWND,
}

impl WindowState {
    #[allow(
        clippy::too_many_lines,
        reason = "one snapshot projects the desktop owners for the WinUI thread"
    )]
    fn modern_snapshot(&self) -> modern_ui::Snapshot {
        use modern_ui::DeviceChoice;
        use traffic_monitor_rs::display_settings::MonitorItem;
        let snapshot = self.snapshot.borrow();
        let display = self.display_settings.borrow();
        let mut gpus = vec![DeviceChoice {
            key: None,
            session: None,
            label: localization::text("ui.automatic_all_hardware_gpus").into(),
        }];
        let mut disks = vec![DeviceChoice {
            key: None,
            session: None,
            label: localization::text("ui.all_physical_disks").into(),
        }];
        if let Some(snapshot) = snapshot.as_ref() {
            gpus.extend(snapshot.gpu.devices.iter().map(|device| {
                DeviceChoice {
                    key: Some(device.key.clone()),
                    session: (snapshot
                        .gpu
                        .devices
                        .iter()
                        .filter(|other| other.key == device.key)
                        .count()
                        > 1)
                    .then(|| device.id.clone()),
                    label: format!("{} ({})", device.name, device.id),
                }
            }));
            disks.extend(snapshot.disk.devices.iter().map(|device| {
                DeviceChoice {
                    key: Some(
                        device
                            .key
                            .clone()
                            .unwrap_or_else(|| format!("unidentified:{}", device.instance)),
                    ),
                    session: None,
                    label: device.instance.clone(),
                }
            }));
        }
        modern_ui::Snapshot {
            display: display.clone(),
            root: Some(self.data_root.clone()),
            monitor: Some(self.process_monitor.handle()),
            base: snapshot
                .as_ref()
                .map(|snapshot| std::sync::Arc::new(snapshot.clone())),
            history: self.monitor.history_snapshot().map(std::sync::Arc::new),
            diagnostics: {
                let log = self.run_log.borrow();
                format!(
                    "{}: {}
{}: {}
{}: {}
{}: {}",
                    localization::text("ui.current_run"),
                    log.run_id(),
                    localization::text("ui.build_label"),
                    BUILD_ID,
                    localization::text("ui.current_log"),
                    log.path().display(),
                    localization::text("ui.crash_evidence"),
                    log.path()
                        .parent()
                        .expect("logs directory")
                        .join("crashes")
                        .display()
                )
            },
            process: Some(self.process_monitor.handle().snapshot()),
            process_settings: self.modern_details_settings.borrow().clone(),
            process_theme: self.process_ranking_preferences.borrow().color_mode,
            geo: self.geo_last_status.borrow().clone(),
            geo_enabled: self
                .geo_updates
                .borrow()
                .as_ref()
                .is_some_and(|m| m.settings().enabled),
            floating: self
                .floating
                .borrow()
                .as_ref()
                .map_or_else(Default::default, FloatingWindow::settings),
            metrics: [
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
            ]
            .map(|item| {
                (
                    item.label().into(),
                    display.item_value(item, snapshot.as_ref()),
                )
            })
            .into(),
            networks: self.connection_items.borrow().clone(),
            network: snapshot
                .as_ref()
                .map_or(NetworkSelection::Automatic, |snapshot| snapshot.selection),
            gpus,
            disks,
            collection: self.login_settings.get().process_monitoring_enabled,
            debug: self.run_log.borrow().debug_enabled(),
            gpu_session: self.monitor.gpu_current_luid(),
            taskbars: self
                .settings_controls
                .borrow()
                .as_ref()
                .map_or_else(Vec::new, SettingsControls::taskbar_choices),
        }
    }

    fn modern_actions(&self, hwnd: HWND) {
        // Release the endpoint borrow before commands that can run a nested native message loop.
        let actions = self
            .modern_ui
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, modern_ui::ModernUi::actions);
        for action in actions {
            match action {
                modern_ui::Action::Dialog(command, reply) => {
                    self.modern_dialog_command(hwnd, command, reply);
                }
                modern_ui::Action::Close => {
                    let access = self.recovery_access();
                    if self.tray.get().present()
                        || access.taskbar_operable
                        || access.floating_operable
                    {
                        if let Some(ui) = self.modern_ui.borrow().as_ref() {
                            ui.hide();
                        }
                    } else {
                        // SAFETY: the same recovery rule as the legacy close path; exit instead of
                        // leaving a hidden application with no usable entry point.
                        unsafe {
                            let _ = PostMessageW(
                                Some(hwnd),
                                WM_COMMAND,
                                WPARAM(usize::from(EXIT_COMMAND)),
                                LPARAM(0),
                            );
                        }
                    }
                }
                modern_ui::Action::Save(candidate, gpu_session) => {
                    let result = self
                        .commit_display_settings(hwnd, candidate.clone(), gpu_session.clone())
                        .map(|_| (candidate, gpu_session));
                    if let Some(ui) = self.modern_ui.borrow().as_ref() {
                        ui.publish(self.modern_snapshot());
                        ui.saved(result);
                    }
                }
                modern_ui::Action::Network(selection) => {
                    self.monitor.select(selection);
                    self.process_monitor.handle().select_network(selection);
                }
                modern_ui::Action::Floating(command, enabled) => {
                    let current = self
                        .floating
                        .borrow()
                        .as_ref()
                        .map(FloatingWindow::settings);
                    let current = current.map(|settings| match command {
                        SHOW_FLOATING => settings.visible,
                        TOPMOST_FLOATING => settings.always_on_top,
                        LOCK_FLOATING => settings.locked,
                        MOUSE_THROUGH_FLOATING => settings.click_through,
                        FULLSCREEN_FLOATING => settings.hide_fullscreen,
                        SHOW_TASKBAR => settings.taskbar_visible,
                        _ => enabled,
                    });
                    if current.is_some_and(|current| current != enabled) {
                        self.floating_command(hwnd, command);
                    }
                }
                modern_ui::Action::Debug(enabled) => {
                    // SAFETY: the existing logging command reads this owned native checkbox.
                    unsafe {
                        SendMessageW(
                            self.debug_checkbox.get(),
                            BM_SETCHECK,
                            Some(WPARAM(usize::from(enabled))),
                            None,
                        );
                    }
                    self.toggle_debug(hwnd);
                }
                modern_ui::Action::Command(command) => {
                    // SAFETY: posting a value-only command to this live controller avoids retaining
                    // a state borrow across dialogs, elevation prompts or other nested message loops.
                    unsafe {
                        let _ = PostMessageW(
                            Some(hwnd),
                            WM_COMMAND,
                            WPARAM(usize::from(command)),
                            LPARAM(0),
                        );
                    }
                }
                modern_ui::Action::Failed(error) => {
                    self.record_event(Event {
                        level: Level::Error,
                        module: "winui",
                        operation: "startup",
                        result: "failed",
                        windows_error: None,
                        details: &error,
                    });
                    self.modern_ui.borrow_mut().take();
                    // SAFETY: preserve a usable settings entry if WinUI cannot initialize.
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    }
                    show_error(&localization::format("ui.winui_start_failed", &[&error]));
                }
            }
        }
    }
}
impl ShortcutTargets for DesktopShortcutTargets<'_> {
    fn open(&mut self, target: ExistingWindow) {
        let command = match target {
            ExistingWindow::Connection => OPEN_NETWORK_DETAILS,
            ExistingWindow::History => OPEN_HISTORY,
            ExistingWindow::Settings => OPEN_COMMAND,
            ExistingWindow::Skin => CHOOSE_SKIN,
        };
        // SAFETY: value-only command reuses this controller's existing native targets.
        unsafe {
            SendMessageW(
                self.hwnd,
                WM_COMMAND,
                Some(WPARAM(usize::from(command))),
                None,
            );
        }
    }
    fn more_info(&mut self, host: ShortcutHost) {
        if host == ShortcutHost::Floating {
            self.state.skin_command(LARGE_SKIN);
        } else {
            self.state.toggle_taskbar_more_info(self.hwnd);
        }
    }
    fn task_manager(&mut self) {
        self.state.task_manager();
    }
    fn program(&mut self, path: &std::path::Path) {
        self.state.launch_shortcut_program(path);
    }
}

impl WindowState {
    fn apply_process_theme(&self) -> Result<(), String> {
        let mode = self.process_ranking_preferences.borrow().color_mode;
        // Retain the owners, then release RefCell guards before native color/theme
        // messages can synchronously reenter desktop dispatch (including dialog navigation).
        let details = self.process_details.borrow().clone();
        let ranking = self.process_ranking.borrow().clone();
        let mut errors = Vec::new();
        if let Some(window) = details.as_ref() {
            if let Err(error) = window.apply_color_mode(mode) {
                errors.push(localization::format(
                    "ui.could_not_apply_the_details_theme",
                    &[&error.to_string()],
                ));
            }
        }
        if let Some(window) = ranking.as_ref() {
            if let Err(error) = window.apply_theme() {
                errors.push(localization::format(
                    "ui.could_not_apply_the_ranking_theme",
                    &[&error.to_string()],
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\r\n"))
        }
    }
    fn open_shortcuts(&self, hwnd: HWND) {
        if let Some(ui) = self.modern_ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Shortcuts);
            return;
        }
        if self.shortcut_window.borrow().is_none() {
            match ShortcutWindow::create(hwnd, self.data_root.clone()) {
                Ok(window) => {
                    self.shortcut_window.replace(Some(window));
                }
                Err(error) => {
                    self.windows_failure("shortcut_settings", &error);
                    return;
                }
            }
        }
        if let Some(window) = self.shortcut_window.borrow().as_ref() {
            if let Err(error) = window.show() {
                show_error(&localization::format(
                    "ui.cannot_read_double_click_actions_the_original_file_is_preserved",
                    &[&error.to_string()],
                ));
            }
        }
    }
    fn apply_shortcut(&self, host: ShortcutHost) {
        if let Some(window) = self.shortcut_window.borrow().as_ref() {
            let result = window.apply(host);
            self.record_event(Event {
                level: if result.is_ok() {
                    Level::Info
                } else {
                    Level::Error
                },
                module: "host_shortcuts",
                operation: "save",
                result: if result.is_ok() { "saved" } else { "failed" },
                windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
                details: &result.as_ref().map_or_else(ToString::to_string, |()| {
                    ShortcutStore::new(&self.data_root)
                        .path(host)
                        .display()
                        .to_string()
                }),
            });
            match result {
                Ok(()) => window.result(localization::text(
                    "ui.applied_and_saved_for_the_next_double_click_the_other_host_s_choice_is_unchanged",
                )),
                Err(error) => window.result(&localization::format(
                    "ui.save_failed_the_previous_choice_remains_and_no_action_ran",
                    &[&error.to_string()],
                )),
            }
        }
    }
    fn launch_shortcut_program(&self, program: &std::path::Path) {
        match host_shortcuts::launch_program(program) {
            Ok(mut child) => {
                // Reap only this explicitly launched child on an ordinary short-lived waiter.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                self.record_event(Event {
                    level: Level::Info,
                    module: "host_shortcuts",
                    operation: "launch",
                    result: "process_created",
                    windows_error: None,
                    details: &program.display().to_string(),
                });
            }
            Err(error) => {
                self.record_event(Event {
                    level: Level::Error,
                    module: "host_shortcuts",
                    operation: "launch",
                    result: "failed",
                    windows_error: error.raw_os_error(),
                    details: &error.to_string(),
                });
                show_error(&localization::format(
                    "ui.cannot_start_the_selected_program_no_other_target_was_run",
                    &[&program.display().to_string(), &error.to_string()],
                ));
            }
        }
    }
    fn task_manager(&self) {
        match host_shortcuts::task_manager_path() {
            Ok(path) => self.launch_shortcut_program(&path),
            Err(error) => show_error(&localization::format(
                "ui.cannot_locate_task_manager",
                &[&error.to_string()],
            )),
        }
    }
    fn host_shortcut(&self, hwnd: HWND, host: ShortcutHost) {
        let choice = match ShortcutStore::new(&self.data_root).load(host) {
            Ok(choice) => choice,
            Err(error) => {
                self.failure("load_host_shortcut", &error);
                show_error(&localization::format(
                    "ui.cannot_execute_the_double_click_action_repair_it_in_host_shortcut_settings",
                    &[&error.to_string()],
                ));
                return;
            }
        };
        if let Err(error) = host_shortcuts::dispatch(
            host,
            &choice,
            &mut DesktopShortcutTargets { state: self, hwnd },
        ) {
            self.failure("dispatch_host_shortcut", &error);
            show_error(&localization::format(
                "ui.double_click_action_was_not_executed",
                &[&error.to_string()],
            ));
        }
    }
    fn toggle_taskbar_more_info(&self, hwnd: HWND) {
        let current = self.display_settings.borrow().clone();
        let result = host_shortcuts::toggle_taskbar_more_info(&current).and_then(|candidate| {
            self.settings_store
                .save(&candidate)
                .map_err(|error| error.to_string())?;
            Ok(candidate)
        });
        match result {
            Ok(candidate) => {
                if let Some(controls) = self.settings_controls.borrow().as_ref() {
                    controls.set_settings(&candidate);
                }
                self.display_settings.replace(candidate);
                self.refresh_memory(hwnd);
                self.reconcile_taskbar(hwnd);
            }
            Err(error) => show_error(&localization::format(
                "ui.more_info_visibility_was_not_changed",
                &[&error],
            )),
        }
    }
    fn today_bytes(&self, date: LocalDate) -> Option<u64> {
        self.monitor
            .history_snapshot()
            .and_then(|snapshot| snapshot.today_bytes(date))
    }
    fn open_language(&self, hwnd: HWND) {
        if let Some(ui) = self.modern_ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Language);
            return;
        }
        let existing = self.language_window.borrow_mut().take();
        let result = existing.map_or_else(|| LanguageWindow::create(hwnd, &self.data_root), Ok);
        match result {
            Ok(window) => {
                window.show();
                self.language_window.replace(Some(window));
            }
            Err(error) => self.windows_failure("open_language_settings", &error),
        }
    }
    fn language_navigation(&self, message: &MSG) -> bool {
        let window = self.language_window.borrow_mut().take();
        let handled = window
            .as_ref()
            .is_some_and(|window| window.navigate(message));
        self.language_window.replace(window);
        handled
    }
    fn floating_content(&self) -> DisplayContent {
        let items = self
            .floating
            .borrow()
            .as_ref()
            .and_then(FloatingWindow::skin_items);
        if let Some(items) = items {
            self.display_settings
                .borrow()
                .content_for_items(self.snapshot.borrow().as_ref(), &items)
                .with_today_traffic(self.today_bytes(LocalDate::now()))
        } else {
            let settings = self.display_settings.borrow();
            let preferences = self.process_ranking_preferences.borrow();
            let content = host_shortcuts::floating_content(
                &settings,
                self.snapshot.borrow().as_ref(),
                &self.process_ranking_model.borrow(),
                preferences.show_process_name,
                self.skin_settings.borrow().large,
            )
            .with_today_traffic(self.today_bytes(LocalDate::now()));
            self.taskbar_appearance.borrow().content(
                content,
                self.snapshot.borrow().as_ref(),
                self.display_observation.get(),
                ThemeState::read(),
            )
        }
    }
    fn apply_skin(&self, mut settings: SkinSettings, save: bool) -> Result<(), String> {
        settings.validate().map_err(|error| error.to_string())?;
        let effective = self
            .skin_theme
            .borrow()
            .selection(
                &settings,
                traffic_monitor_rs::taskbar_appearance::ThemeState::read().light,
            )
            .map_err(|e| e.to_string())?;
        let model = effective
            .directory
            .as_ref()
            .map(|path| LegacySkin::read(path))
            .transpose()
            .map_err(|e| e.to_string())?;
        let relative_choice = settings
            .directory
            .as_ref()
            .is_some_and(|path| path.is_relative());
        if let Some(model) = model
            .as_ref()
            .filter(|_| relative_choice && !self.skin_theme.borrow().auto_adapt)
        {
            settings.directory = Some(model.directory.clone());
        }
        let warnings = model
            .as_ref()
            .map_or_else(String::new, |skin| skin.warnings.join("\r\n"));
        // Validate preferences before replacing live native resources.
        if let Some(font) = &settings.font {
            if !(1..=200).contains(&font.points) || font.style > 15 || font.name.is_empty() {
                return Err(localization::text(
                    "ui.font_size_must_be_1_200_style_0_15_and_the_name_must_not_be_empty",
                )
                .into());
            }
        }
        if let Some(view) = self.floating.borrow().as_ref() {
            view.set_skin(model, effective).map_err(|e| {
                localization::format(
                    "ui.could_not_load_the_background_or_apply_the_skin",
                    &[&e.to_string()],
                )
            })?;
        }
        self.skin_settings.replace(settings.clone());
        if save {
            self.skin_store.save(&settings).map_err(|e| {
                localization::format(
                    "ui.appearance_applied_but_could_not_be_saved",
                    &[&e.to_string()],
                )
            })?;
        }
        if let Some(view) = self.floating.borrow().as_ref() {
            view.update(self.floating_content())
                .map_err(|e| e.to_string())?;
        }
        if let Some(window) = self.skin_window.borrow().as_ref() {
            window.result(&localization::format(
                if save {
                    "ui.applied_and_saved_with_details"
                } else {
                    "ui.applied_with_details"
                },
                &[&warnings],
            ));
        }
        Ok(())
    }
    fn skin_command(&self, command: u16) {
        if command == CHOOSE_SKIN {
            if let Some(window) = self.skin_window.borrow().as_ref() {
                window.set_theme(&self.skin_theme.borrow());
                window.show(&self.skin_settings.borrow());
            }
            return;
        }
        let candidate = match command {
            APPLY_SKIN => self.skin_window.borrow().as_ref().map_or_else(
                || Err(localization::text("ui.the_skin_settings_window_is_unavailable").into()),
                SkinWindow::candidate,
            ),
            LARGE_SKIN => {
                let mut settings = self.skin_settings.borrow().clone();
                settings.large = !settings.large;
                Ok(settings)
            }
            RESET_SKIN => Ok(SkinSettings::default()),
            _ => return,
        };
        let settings = match candidate {
            Ok(settings) => settings,
            Err(error) => {
                if let Some(window) = self.skin_window.borrow().as_ref() {
                    window.result(&error);
                }
                return;
            }
        };
        if matches!(command, APPLY_SKIN | RESET_SKIN) {
            let theme = if command == RESET_SKIN {
                SkinThemeSettings::default()
            } else {
                let window = self.skin_window.borrow();
                let Some(window) = window.as_ref() else {
                    return;
                };
                window.theme_candidate()
            };
            if let Err(error) = self.skin_theme_store.save(&theme) {
                self.failure("skin_theme_save", error.to_string());
                if let Some(window) = self.skin_window.borrow().as_ref() {
                    window.result(&localization::format(
                        "ui.theme_skin_choices_were_not_saved_or_applied",
                        &[&error.to_string()],
                    ));
                }
                return;
            }
            self.skin_theme.replace(theme);
        }
        if let Err(error) = self.apply_skin(settings, true) {
            self.failure("skin_apply", &error);
            if let Some(window) = self.skin_window.borrow().as_ref() {
                window.result(&localization::format(
                    "ui.the_skin_operation_did_not_complete_you_can_edit_the_path_or_restore_the_default_appeara",
                    &[&error],
                ));
            }
        }
    }
    fn skin_theme_changed(&self) {
        if !self.skin_theme.borrow().auto_adapt {
            return;
        }
        let settings = self.skin_settings.borrow().clone();
        if let Err(error) = self.apply_skin(settings, false) {
            self.failure("skin_theme_apply", &error);
            if let Some(window) = self.skin_window.borrow().as_ref() {
                window.result(&localization::format(
                    "ui.the_theme_target_could_not_be_loaded_the_current_appearance_is_retained_edit_the_folder",
                    &[&error],
                ));
            }
        }
    }
    fn refresh_process_ranking(&self) {
        let view = self.process_monitor.handle().snapshot();
        if self.process_ranking_revision.replace(view.revision) != view.revision {
            self.process_ranking_model.replace((*view.ranking).clone());
        }
        if let Some(window) = self.process_ranking.borrow().as_ref() {
            window.refresh(self.display_settings.borrow().network_unit(), &view.text);
        }
    }
    fn open_process_ranking(&self, direction: Option<Direction>) {
        if let Some(ui) = self.modern_ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Ranking);
            return;
        }
        self.refresh_process_ranking();
        if let Some(window) = self.process_ranking.borrow().as_ref() {
            if let Some(direction) = direction {
                window.show_direction(direction);
            } else {
                window.show();
            }
        }
        self.record_event(Event {
            level: Level::Info,
            module: "process_ranking",
            operation: "open",
            result: "ok",
            windows_error: None,
            details: &format!(
                "direction={direction:?}; shared process snapshot; no collection/lease change"
            ),
        });
    }
    fn stop_collection(&self, reason: CollectionStopReason) {
        if self.ending.replace(true) {
            return;
        }
        self.process_monitor.handle().shutdown(reason);
        if let Some(manager) = self.geo_updates.borrow_mut().as_mut() {
            manager.shutdown();
        }
        self.monitor.request_stop();
        self.record_event(Event {level:Level::Info,module:"process_monitor",operation:match reason {CollectionStopReason::UserExit=>"user_exit",CollectionStopReason::SessionEnding=>"session_ending"},result:"stop_requested",windows_error:None,details:"desktop lifecycle ending; collection request released; automatic recovery disabled"});
    }
    fn apply_login_settings(&self) {
        if self.ending.get() {
            return;
        }
        let window = self.login_window.borrow();
        let Some(window) = window.as_ref() else {
            return;
        };
        let candidate = window.read();
        let result = std::env::current_exe().and_then(|executable| {
            candidate.apply(&self.data_root, &LoginStartup::default(), &executable)
        });
        match result {
            Ok(()) => {
                self.login_settings.set(candidate);
                self.process_monitor
                    .handle()
                    .request_collection(candidate.process_monitoring_enabled);
                let actual = std::env::current_exe()
                    .and_then(|executable| LoginStartup::default().status(candidate, &executable))
                    .map_or_else(
                        |error| {
                            localization::format(
                                "ui.could_not_confirm_the_actual_sign_in_registration_status",
                                &[&error.to_string()],
                            )
                        },
                        |status| status.description().to_owned(),
                    );
                window.status(&localization::format("ui.saved_see_the_service_panel_for_process_monitoring_service_status_and_failures_installat", &[&actual]));
            }
            Err(ref error) => {
                window.status(&localization::format(
                    "ui.save_failed_the_original_file_is_retained_and_the_collection_choice_was_not_changed",
                    &[&error.to_string()],
                ));
            }
        }
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "login",
            operation: "apply_settings",
            result: if result.is_ok() { "saved" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result.as_ref().map_or_else(ToString::to_string, |()| {
                format!(
                    "startup={} collection={}",
                    candidate.login_startup_enabled, candidate.process_monitoring_enabled
                )
            }),
        });
    }
    fn set_collection_preference(&self, enabled: bool) {
        if self.ending.get() {
            return;
        }
        let candidate = LoginSettings {
            process_monitoring_enabled: enabled,
            ..self.login_settings.get()
        };
        // A user's stop must release the live request even when preferences cannot be saved.
        if !enabled {
            self.process_monitor.handle().request_collection(false);
        }
        let result = candidate.save(&self.data_root);
        if result.is_ok() {
            self.login_settings.set(candidate);
            if enabled {
                self.process_monitor.handle().request_collection(true);
            }
            if let Some(window) = self.login_window.borrow().as_ref() {
                window.set_settings(candidate);
                window.status(localization::text(
                    "ui.process_monitoring_choice_saved_sign_in_registration_keeps_its_last_explicitly_applied_s",
                ));
            }
        } else if let Err(ref error) = result {
            if !enabled {
                self.login_settings.set(candidate);
                if let Some(window) = self.login_window.borrow().as_ref() {
                    window.set_settings(candidate);
                    window.status(&localization::format(
                        "ui.collection_stopped_but_the_disabled_choice_could_not_be_saved_the_original_choice_may_ap",
                        &[&error.to_string()],
                    ));
                }
            }
            show_error(&if enabled {
                localization::format(
                    "ui.could_not_save_the_process_monitoring_choice_collection_was_not_enabled",
                    &[&error.to_string()],
                )
            } else {
                localization::format(
                    "ui.collection_stopped_but_the_disabled_choice_could_not_be_saved_the_original_choice_may_ap",
                    &[&error.to_string()],
                )
            });
        }
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "login",
            operation: "collection_preference",
            result: if result.is_ok() { "saved" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result
                .as_ref()
                .map_or_else(ToString::to_string, |()| format!("enabled={enabled}")),
        });
    }
    fn refresh_process_details(&self, timed: bool) {
        let handle = self.process_monitor.handle();
        self.record_process_history_events();
        let view = handle.snapshot();
        let changed = self.process_details_revision.replace(view.revision) != view.revision;
        if changed {
            self.process_details_model
                .borrow_mut()
                .replace_activity(view.retained_activity());
        }
        if let Some(window) = self.process_details.borrow().as_ref() {
            if !timed && changed {
                window.refresh();
            }
        }
    }
    fn record_process_history_events(&self) {
        let handle = self.process_monitor.handle();
        if let Some(result) = handle.take_history_import_result() {
            self.complete_modern_process_import(&result);
            if let Some(window) = self.process_import.borrow().as_ref() {
                let summary = result.as_ref().map_or_else(
                    |error| localization::format("ui.history_import_failed", &[error]),
                    Clone::clone,
                );
                window.append_result(&summary);
                window.finish_operation();
            }
            self.record_event(Event {
                level: if result.is_ok() {
                    Level::Info
                } else {
                    Level::Error
                },
                module: "process_import",
                operation: "history_import",
                result: if result.is_ok() { "saved" } else { "failed" },
                windows_error: None,
                details: result.as_ref().map_or_else(
                    String::as_str,
                    |_| "Confirmed process history snapshot saved; native observations retained",
                ),
            });
        }
        for diagnostic in handle.history_diagnostics() {
            self.record_event(Event {
                level: if diagnostic.result == "failed" {
                    Level::Error
                } else {
                    Level::Info
                },
                module: "process_history",
                operation: diagnostic.operation,
                result: diagnostic.result,
                windows_error: diagnostic.windows_error,
                details: &diagnostic.message,
            });
        }
    }
    fn refresh_geo_updates(&self) {
        if self.ending.get() {
            return;
        }
        let snapshot = {
            let mut owner = self.geo_updates.borrow_mut();
            owner.as_mut().map(|manager| {
                let installed = manager.poll();
                manager.tick(std::time::SystemTime::now());
                (
                    installed,
                    manager.settings().enabled,
                    manager.status().clone(),
                )
            })
        };
        if let Some((installed, enabled, status)) = snapshot {
            if let Some(details) = self.process_details.borrow().as_ref() {
                details.sync_geolocation(enabled, installed);
            }
            let previous = self.geo_last_status.borrow().clone();
            for (family, old) in [
                (&status.ipv4, previous.as_ref().map(|status| &status.ipv4)),
                (&status.ipv6, previous.as_ref().map(|status| &status.ipv6)),
            ] {
                if old == Some(family) {
                    continue;
                }
                if matches!(
                    family.phase,
                    traffic_monitor_rs::geolocation::update::UpdatePhase::Updated
                        | traffic_monitor_rs::geolocation::update::UpdatePhase::Failed
                ) {
                    let error = family.update_error.as_ref();
                    self.record_event(Event {
                        level: if error.is_some() {
                            Level::Warning
                        } else {
                            Level::Info
                        },
                        module: "geolocation-updates",
                        operation: error.map_or("install database", |error| error.operation),
                        result: if error.is_some() { "failed" } else { "updated" },
                        windows_error: error.and_then(|error| error.windows_error),
                        details: &format!(
                            "family={} available={} source={} {}",
                            family.family.name(),
                            family.available,
                            family.source.as_deref().unwrap_or("none"),
                            error.map_or_else(String::new, ToString::to_string)
                        ),
                    });
                }
            }
            self.geo_last_status.replace(Some(status));
        }
        let geo_window = self.geo_database_window.borrow().clone();
        if let Some(window) = geo_window {
            window.refresh();
        }
    }
    fn import_process_data(&self, _hwnd: HWND) {
        let owner = self.process_import.borrow();
        let Some(window) = owner.as_ref() else {
            return;
        };
        let dpi = self
            .process_details
            .borrow()
            .as_ref()
            .map_or(96, |window| window.dpi());
        if let Err(error) = window.begin_preview(&self.data_root, dpi) {
            window.set_result(&error.to_string());
            self.record_event(Event {
                level: Level::Error,
                module: "process_import",
                operation: "preview_or_apply",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
    }
    fn poll_process_import(&self, hwnd: HWND) {
        use traffic_monitor_rs::process_import::ImportReply;
        if self.ending.get() {
            return;
        }
        let owner = self.process_import.borrow();
        let Some(window) = owner.as_ref() else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            match window.poll()? {
                Some(ImportReply::Prepared(prepared)) => {
                    let errors = [
                        prepared.import.settings.as_ref().err(),
                        prepared.import.history.as_ref().err(),
                    ]
                    .into_iter()
                    .flatten()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                    if !errors.is_empty() {
                        self.record_event(Event {
                            level: Level::Warning,
                            module: "process_import",
                            operation: "prepare",
                            result: "source_errors",
                            windows_error: None,
                            details: &errors.join("; "),
                        });
                    }
                    window.confirm_prepared(*prepared)?;
                }
                Some(ImportReply::Committed(result)) => {
                    self.process_monitor.handle().reload_refresh_settings();
                    let mut summary = result.summary;
                    if let Some(settings) = result.ranking {
                        self.process_ranking_preferences.replace(settings);
                        if let Err(error) = self.apply_process_theme() {
                            summary.push('\n');
                            summary.push_str(&error);
                        }
                    }
                    if let Some(settings) = result.details {
                        if let Some(details) = self.process_details.borrow().as_ref() {
                            if let Err(error) = details.apply_settings(&settings) {
                                summary.push_str(&localization::format(
                                    "ui.details_runtime_apply_failed",
                                    &[&error.to_string()],
                                ));
                            }
                        }
                    }
                    self.refresh_memory(hwnd);
                    self.reconcile_taskbar(hwnd);
                    match result.history {
                        Ok(history) => {
                            self.process_monitor.handle().import_history(history);
                            summary.push_str(localization::text(
                                "ui.history_queued_for_independent_persistence_result_follows",
                            ));
                        }
                        Err(error) => {
                            window.finish_operation();
                            summary.push_str(&localization::format(
                                "ui.history_not_imported",
                                &[&error.to_string()],
                            ));
                        }
                    }
                    window.set_result(&summary);
                    self.record_event(Event{level:Level::Info,module:"process_import",operation:"confirmed_import",result:"settings_processed",windows_error:None,details:"Confirmed settings worker returned per-file outcomes; history result follows independently"});
                }
                Some(ImportReply::Failed(error)) => {
                    window.set_result(&error);
                    self.record_event(Event {
                        level: Level::Error,
                        module: "process_import",
                        operation: "prepare",
                        result: "failed",
                        windows_error: None,
                        details: &error,
                    });
                }
                None => {}
            }
            Ok(())
        })();
        if let Err(error) = result {
            window.set_result(&error.to_string());
            self.record_event(Event {
                level: Level::Error,
                module: "process_import",
                operation: "worker_prepare_or_apply",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
    }
    fn floating_command(&self, hwnd: HWND, command: u16) {
        let result = {
            let floating = self.floating.borrow();
            let Some(view) = floating.as_ref() else {
                return;
            };
            let mut settings = view.settings();
            match command {
                SHOW_FLOATING => settings.visible = !settings.visible,
                TOPMOST_FLOATING => settings.always_on_top = !settings.always_on_top,
                LOCK_FLOATING => settings.locked = !settings.locked,
                MOUSE_THROUGH_FLOATING => settings.click_through = !settings.click_through,
                FULLSCREEN_FLOATING => settings.hide_fullscreen = !settings.hide_fullscreen,
                SHOW_TASKBAR => settings.taskbar_visible = !settings.taskbar_visible,
                ALLOW_OUTSIDE_FLOATING => {
                    settings.allow_outside = Some(!settings.allow_outside.unwrap_or(false));
                }
                c if (OPACITY_FLOATING..OPACITY_FLOATING + 4).contains(&c) => {
                    settings.opacity = Some(OPACITY_CHOICES[usize::from(c - OPACITY_FLOATING)]);
                }
                RECOVER_FLOATING => {
                    settings.visible = true;
                    settings.click_through = false;
                    settings.locked = false;
                    settings.position = None;
                }
                _ => return,
            }
            (if command == RECOVER_FLOATING {
                view.recover()
            } else {
                view.apply(settings)
            })
            .map_err(|e| e.to_string())
            .and_then(|()| {
                self.floating_store.save(&view.settings()).map_err(|e| {
                    localization::format(
                        "ui.applied_to_the_current_floating_window_but_could_not_save_to",
                        &[
                            &self.floating_store.path().display().to_string(),
                            &e.to_string(),
                        ],
                    )
                })
            })
        };
        if let Err(error) = result {
            self.failure("floating_settings", &error);
            show_error(&localization::format(
                "ui.could_not_save_or_apply_floating_window_settings",
                &[&error],
            ));
        } else {
            self.floating_activation_pending.set(false);
        }
        if command == SHOW_TASKBAR {
            if let Err(error) = self.apply_floating_taskbar_visibility(hwnd) {
                self.failure("detach_taskbar", error);
            }
        }
        self.reconcile_tray(hwnd);
    }
    fn apply_floating_taskbar_visibility(&self, hwnd: HWND) -> Result<(), String> {
        let enabled = self
            .floating
            .borrow()
            .as_ref()
            .is_none_or(|v| v.settings().taskbar_visible);
        let detached = if enabled {
            Ok(())
        } else {
            self.taskbar_unavailable_since.set(None);
            let mut slot = self.taskbar.borrow_mut();
            let released = slot
                .as_mut()
                .map_or(Ok(()), |taskbar| taskbar.try_detach().map(|_| ()));
            if released.is_ok() {
                slot.take();
            }
            released
        };
        self.reconcile_taskbar(hwnd);
        detached
    }
    fn save_floating(&self) {
        if self.floating_activation_pending.get() {
            return;
        }
        let result = self
            .floating
            .borrow()
            .as_ref()
            .map(|view| self.floating_store.save(&view.settings()));
        if let Some(Err(error)) = result {
            self.failure("save_floating", error);
        }
    }
    fn floating_menu(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            CheckMenuItem, MF_BYCOMMAND, MF_CHECKED, MF_UNCHECKED,
        };
        if let Some(view) = self.floating.borrow().as_ref() {
            let s = view.settings();
            if let Some(options) = self.options.borrow().as_ref() {
                options.update_window(&s);
            }
            for (command, checked) in [
                (SHOW_FLOATING, s.visible),
                (TOPMOST_FLOATING, s.always_on_top),
                (LOCK_FLOATING, s.locked),
                (MOUSE_THROUGH_FLOATING, s.click_through),
                (FULLSCREEN_FLOATING, s.hide_fullscreen),
                (SHOW_TASKBAR, s.taskbar_visible),
                (ALLOW_OUTSIDE_FLOATING, s.allow_outside.unwrap_or(false)),
                (OPACITY_FLOATING, s.opacity.unwrap_or(100) == 100),
                (OPACITY_FLOATING + 1, s.opacity == Some(80)),
                (OPACITY_FLOATING + 2, s.opacity == Some(60)),
                (OPACITY_FLOATING + 3, s.opacity == Some(40)),
            ] {
                // SAFETY: the controller owns its live popup menu; these are value-only item updates.
                unsafe {
                    CheckMenuItem(
                        self.popup,
                        u32::from(command),
                        (MF_BYCOMMAND | if checked { MF_CHECKED } else { MF_UNCHECKED }).0,
                    );
                }
            }
        }
        self.update_tray_menu();
    }

    fn recovery_access(&self) -> RecoveryAccess {
        let taskbar_operable = self.taskbar.borrow().as_ref().is_some_and(|view| {
            view.status()
                .is_ok_and(|status| status.visible && status.is_child)
        });
        let floating_operable = self.floating.borrow().as_ref().is_some_and(|view| {
            // Locked windows still expose their context menu; click-through and hidden windows do not.
            // SAFETY: this is the floating view's live HWND; the query does not mutate the view.
            !view.settings().click_through && unsafe { IsWindowVisible(view.hwnd()).as_bool() }
        });
        RecoveryAccess {
            taskbar_operable,
            floating_operable,
        }
    }

    fn update_tray_menu(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            CheckMenuItem, EnableMenuItem, MF_BYCOMMAND, MF_CHECKED, MF_ENABLED, MF_GRAYED,
            MF_UNCHECKED,
        };
        let settings = self.tray_settings.get();
        let access = self.recovery_access();
        let protected =
            self.tray.get().present() && !access.taskbar_operable && !access.floating_operable;
        let selected = self.tray.get().icon().unwrap_or_else(|| {
            settings.effective_icon(traffic_monitor_rs::tray::native::system_light())
        });
        // SAFETY: these menus and value-only item IDs belong to this UI thread.
        unsafe {
            for index in 0..6u16 {
                CheckMenuItem(
                    self.tray_menu,
                    u32::from(TRAY_ICON_FIRST + index),
                    (MF_BYCOMMAND
                        | if selected == u8::try_from(index).expect("six icons") {
                            MF_CHECKED
                        } else {
                            MF_UNCHECKED
                        })
                    .0,
                );
            }
            CheckMenuItem(
                self.tray_menu,
                u32::from(TRAY_AUTO),
                (MF_BYCOMMAND
                    | if settings.auto_adapt {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    })
                .0,
            );
            CheckMenuItem(
                self.tray_menu,
                u32::from(TRAY_SHOW),
                (MF_BYCOMMAND
                    | if self.tray.get().present() {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    })
                .0,
            );
            let _ = EnableMenuItem(
                self.tray_menu,
                u32::from(TRAY_SHOW),
                MF_BYCOMMAND | if protected { MF_GRAYED } else { MF_ENABLED },
            );
        }
    }

    fn tray_command(&self, hwnd: HWND, command: u16) {
        if command == TRAY_SETTINGS {
            self.update_tray_menu();
            show_popup(hwnd, self.tray_menu, None);
            return;
        }
        let mut candidate = self.tray_settings.get();
        match command {
            TRAY_AUTO => {
                if candidate.auto_adapt {
                    candidate = TraySettings::new(self.tray.get().icon().unwrap_or_else(|| candidate.effective_icon(traffic_monitor_rs::tray::native::system_light())), false, candidate.show).expect("effective icon is valid");
                } else {
                    candidate.auto_adapt = true;
                }
            }
            TRAY_SHOW => candidate.show = !self.tray.get().present(),
            TRAY_ICON_FIRST..=TRAY_ICON_LAST => {
                candidate = TraySettings::new(
                    u8::try_from(command - TRAY_ICON_FIRST).expect("six icons"),
                    candidate.auto_adapt,
                    candidate.show,
                )
                .expect("menu icon is valid");
            }
            _ => return,
        }
        if command == TRAY_SHOW
            && !candidate.show
            && candidate.effective_visible(self.recovery_access())
        {
            show_error(localization::text(
                "ui.the_tray_stays_visible_because_the_taskbar_entry_is_unavailable_and_the_floating_window",
            ));
            return;
        }
        match self.reconcile_tray_choice(hwnd, candidate) {
            Ok(()) => {
                self.tray_settings.set(candidate);
                if let Err(error) = TrayStore::new(&self.data_root).save(candidate) {
                    self.record_event(Event {
                        level: Level::Error,
                        module: "tray",
                        operation: "save",
                        result: "failed",
                        windows_error: error.raw_os_error(),
                        details: &error.to_string(),
                    });
                    show_error(&localization::format(
                        "ui.tray_choice_applied_but_could_not_be_saved",
                        &[&error.to_string()],
                    ));
                } else {
                    self.record_event(Event {
                        level: Level::Info,
                        module: "tray",
                        operation: "save",
                        result: "saved",
                        windows_error: None,
                        details: &format!("{} selected={} auto_adapt={} requested_show={} actual_icon={:?} actual_show={}", TrayStore::new(&self.data_root).path().display(), candidate.selected(), candidate.auto_adapt, candidate.show, self.tray.get().icon(), self.tray.get().present()),
                    });
                }
            }
            Err(error) => {
                self.record_tray_error(&error);
                show_error(&localization::format(
                    "ui.tray_request_incomplete_actual_state_retained",
                    &[&error],
                ));
            }
        }
        self.update_tray_menu();
    }

    fn record_tray_error(&self, error: &str) {
        if self.tray_error.borrow().as_deref() != Some(error) {
            self.record_event(Event {
                level: Level::Error,
                module: "tray",
                operation: "reconcile",
                result: "failed",
                windows_error: None,
                details: error,
            });
            self.tray_error.replace(Some(error.to_owned()));
        }
    }

    fn reconcile_tray_choice(&self, hwnd: HWND, settings: TraySettings) -> Result<(), String> {
        let selected = settings.effective_icon(traffic_monitor_rs::tray::native::system_light());
        let visible = settings.effective_visible(self.recovery_access());
        if visible && self.tray_icons.is_none() {
            return Err(localization::text("ui.tray_icon_resources_are_unavailable_basic_monitoring_and_settings_remain_available").into());
        }
        let revision = self.shell_revision.get();
        let mut registration = self.tray.get();
        let was_registered = registration.present() && registration.version4();
        let result = registration.reconcile(selected, visible, |operation| {
            let mut data = self.tray_data(hwnd);
            let (action, name) = match operation {
                TrayOperation::Add(index) => {
                    data.hIcon = self
                        .tray_icons
                        .as_ref()
                        .and_then(|icons| icons.get(index))
                        .ok_or_else(|| "Tray icon resource unavailable".to_owned())?;
                    (NIM_ADD, "NIM_ADD")
                }
                TrayOperation::Modify(index) => {
                    data.hIcon = self
                        .tray_icons
                        .as_ref()
                        .and_then(|icons| icons.get(index))
                        .ok_or_else(|| "Tray icon resource unavailable".to_owned())?;
                    (NIM_MODIFY, "NIM_MODIFY")
                }
                TrayOperation::Delete => (NIM_DELETE, "NIM_DELETE"),
                TrayOperation::SetVersion => {
                    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                    (NIM_SETVERSION, "NIM_SETVERSION")
                }
            };
            // SAFETY: this initialized notification references our live owner and owned icon; the
            // buffers and resources outlive Shell's synchronous request. ID is stable across retries.
            if unsafe { Shell_NotifyIconW(action, &raw const data) }.as_bool() {
                Ok(())
            } else {
                Err(format!("Shell_NotifyIconW({name}) returned false"))
            }
        });
        // A nested reconstruction notification invalidates any observation from the previous Shell.
        if revision == self.shell_revision.get() {
            self.tray.set(registration);
        } else {
            return Err("Shell reconstruction interrupted the tray request".into());
        }
        if result.is_ok() && !was_registered && registration.present() && registration.version4() {
            self.record_event(Event {
                level: Level::Info,
                module: "desktop",
                operation: if revision != 0 || self.tray_error.borrow().is_some() {
                    "tray_recovery"
                } else {
                    "tray_register"
                },
                result: "ok",
                windows_error: None,
                details: &format!(
                    "notification registration and version negotiation completed; actual_icon={:?}",
                    registration.icon()
                ),
            });
        }
        result
    }

    fn reconcile_tray(&self, hwnd: HWND) {
        match self.reconcile_tray_choice(hwnd, self.tray_settings.get()) {
            Ok(()) => {
                if self.tray_error.borrow_mut().take().is_some() {
                    self.record_event(Event {
                        level: Level::Info,
                        module: "tray",
                        operation: "reconcile",
                        result: "recovered",
                        windows_error: None,
                        details: "notification icon state reconciled",
                    });
                }
            }
            Err(error) => {
                self.record_tray_error(&error);
                if !self.tray.get().present()
                    && !self.recovery_access().taskbar_operable
                    && !self.recovery_access().floating_operable
                {
                    restore(hwnd);
                }
            }
        }
    }
    fn refresh_notifications(&self, hwnd: HWND) {
        let Some(window) = self.notifications.borrow().as_ref().map(|window| {
            for event in window.events() {
                self.record_event(Event {
                    level: if event.error.is_some() {
                        Level::Error
                    } else {
                        Level::Info
                    },
                    module: "notifications",
                    operation: event.operation,
                    result: if event.error.is_some() {
                        "failed"
                    } else {
                        "ok"
                    },
                    windows_error: event.windows_error,
                    details: event
                        .error
                        .as_deref()
                        .unwrap_or("reminder settings applied"),
                });
            }
            let date = LocalDate::now();
            let total = self.today_bytes(date);
            window.evaluate(date, total, self.memory_reading.get())
        }) else {
            return;
        };
        for notification in window {
            self.deliver_notification(hwnd, &notification);
        }
    }

    fn deliver_notification(&self, hwnd: HWND, notification: &Notification) {
        let result = if self.tray.get().present() {
            traffic_monitor_rs::notifications::submit_to_tray(hwnd, TRAY_ID, notification)
        } else {
            Err(std::io::Error::other("tray icon unavailable"))
        };
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Warning
            },
            module: "notifications",
            operation: "tray_notification",
            result: if result.is_ok() {
                "submitted"
            } else {
                "failed"
            },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &format!(
                "{}; {}; {:?}; Windows controls display/suppression",
                notification.title, notification.message, result
            ),
        });
    }

    fn display_content(&self) -> DisplayContent {
        let preferences = self.process_ranking_preferences.borrow();
        let content = self
            .display_settings
            .borrow()
            .content_with_processes(
                self.snapshot.borrow().as_ref(),
                &self.process_ranking_model.borrow(),
                preferences.show_process_name,
            )
            .with_today_traffic(self.today_bytes(LocalDate::now()))
            .with_ranking_area(if preferences.transparent_area {
                preferences.transparent_width
            } else {
                0
            });
        self.taskbar_appearance.borrow().content(
            content,
            self.snapshot.borrow().as_ref(),
            self.display_observation.get(),
            ThemeState::read(),
        )
    }
    fn open_appearance(&self, hwnd: HWND) {
        if let Some(ui) = self.modern_ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Appearance);
            return;
        }
        if self.appearance_window.borrow().is_none() {
            match AppearanceWindow::create(
                hwnd,
                self.data_root.clone(),
                Rc::clone(&self.taskbar_appearance),
            ) {
                Ok(window) => {
                    window.set_log(Rc::clone(&self.run_log));
                    self.appearance_window.replace(Some(window));
                }
                Err(error) => {
                    self.windows_failure("open_taskbar_appearance", &error);
                    return;
                }
            }
        }
        if let Some(window) = self.appearance_window.borrow().as_ref() {
            window.refresh(
                &self.display_settings.borrow(),
                self.snapshot.borrow().as_ref(),
                self.today_bytes(LocalDate::now()),
                self.display_observation.get(),
                ThemeState::read(),
            );
            window.show();
        }
    }
    fn apply_display_settings(&self, hwnd: HWND) {
        let candidate = self
            .settings_controls
            .borrow()
            .as_ref()
            .expect("settings controls created")
            .read();
        let candidate = match candidate {
            Ok(settings) => settings,
            Err(error) => {
                self.settings_controls
                    .borrow()
                    .as_ref()
                    .expect("settings controls created")
                    .status(&error);
                self.record_event(Event {
                    level: Level::Warning,
                    module: "settings",
                    operation: "validate_display",
                    result: "rejected",
                    windows_error: None,
                    details: &error,
                });
                return;
            }
        };
        let gpu_session = self
            .settings_controls
            .borrow()
            .as_ref()
            .and_then(SettingsControls::gpu_current_luid);
        let result = self.commit_display_settings(hwnd, candidate, gpu_session);
        if let Some(controls) = self.settings_controls.borrow().as_ref() {
            controls.status(&result.unwrap_or_else(|error| error));
        }
    }

    fn commit_display_settings(
        &self,
        hwnd: HWND,
        candidate: DisplaySettings,
        gpu_session: Option<String>,
    ) -> Result<String, String> {
        self.settings_store.save(&candidate).map_err(|error| {
            self.record_event(Event {
                level: Level::Error,
                module: "settings",
                operation: "save_display",
                result: "failed",
                windows_error: error.windows_error,
                details: &error.to_string(),
            });
            localization::format("ui.not_applied_or_saved", &[&error.to_string()])
        })?;
        self.monitor
            .set_refresh_interval(candidate.refresh_interval())
            .map_err(|error| {
                self.record_event(Event {
                    level: Level::Error,
                    module: "settings",
                    operation: "apply_display",
                    result: "failed",
                    windows_error: None,
                    details: &error,
                });
                localization::format(
                    "ui.settings_saved_but_the_sampling_interval_was_not_applied",
                    &[&error],
                )
            })?;
        self.monitor
            .set_cpu_usage_method(candidate.cpu_usage_method());
        self.monitor
            .select_gpu_current(candidate.gpu_device().map(str::to_owned), gpu_session);
        self.monitor
            .select_disk(candidate.disk_device().map(str::to_owned));
        if let Some(controls) = self.settings_controls.borrow().as_ref() {
            controls.set_settings(&candidate);
        }
        self.display_settings.replace(candidate);
        self.record_event(Event {
            level: Level::Info,
            module: "settings",
            operation: "save_display",
            result: "ok",
            windows_error: None,
            details: &self.settings_store.path().display().to_string(),
        });
        self.refresh_memory(hwnd);
        self.reconcile_taskbar(hwnd);
        Ok(localization::format(
            "ui.applied_and_saved",
            &[&self.settings_store.path().display().to_string()],
        ))
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one confirmed import applies concrete feature groups and reports their combined runtime result"
    )]
    fn import_host_settings(&self, hwnd: HWND) {
        let import_window = self.host_settings_import.borrow();
        let Some(window) = import_window.as_ref() else {
            return;
        };
        let result = (|| -> std::io::Result<Option<traffic_monitor_rs::host_settings::SettingsImportResult>> {
            let Some((import, policy)) = window.confirmed_snapshot(&self.host_settings_store)?
            else {
                return Ok(None);
            };
            self.commit_host_import(hwnd, &import, policy).map(Some)
        })();
        match result {
            Ok(Some(imported)) => {
                window.set_result(&imported.summary);
                self.record_event(Event {
                    level: if imported.has_failures {
                        Level::Warning
                    } else {
                        Level::Info
                    },
                    module: "host_settings",
                    operation: "import",
                    result: if imported.has_failures {
                        "partial_failure"
                    } else {
                        "completed"
                    },
                    windows_error: imported.windows_error,
                    details: &imported.summary,
                });
            }
            Ok(None) => window.set_result(localization::text(
                "ui.cancelled_this_configuration_snapshot_was_not_committed",
            )),
            Err(error) => {
                let message = localization::format(
                    "ui.configuration_import_failed_the_original_files_stay_unchanged",
                    &[&error.to_string()],
                );
                window.set_result(&message);
                self.record_event(Event {
                    level: Level::Error,
                    module: "host_settings",
                    operation: "import",
                    result: "failed",
                    windows_error: traffic_monitor_rs::host_settings::windows_error(&error),
                    details: &message,
                });
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one confirmed transaction applies the imported feature groups and preserves their outcomes"
    )]
    fn commit_host_import(
        &self,
        hwnd: HWND,
        import: &traffic_monitor_rs::host_settings::HostSettingsImport,
        policy: traffic_monitor_rs::host_settings::ReimportPolicy,
    ) -> std::io::Result<traffic_monitor_rs::host_settings::SettingsImportResult> {
        let executable = std::env::current_exe()?;
        let mut imported = self.host_settings_store.commit_with_login_registration(
            import,
            policy,
            &LoginStartup::default(),
            &executable,
        )?;
        if imported.tray_applied {
            self.tray_settings
                .set(TrayStore::new(&self.data_root).load()?);
            if let Err(error) = self.reconcile_tray_choice(hwnd, self.tray_settings.get()) {
                imported.has_failures = true;
                self.record_tray_error(&error);
                imported.summary.push_str(&localization::format(
                    "ui.tray_choice_saved_but_the_current_shell_request_is_incomplete",
                    &[&error],
                ));
            }
        }
        if self.host_settings_store.promote_retained_skin_themes()? {
            self.skin_theme.replace(self.skin_theme_store.load()?);
            self.skin_theme_changed();
            imported.summary.push_str(localization::text(
                "ui.theme_skin_choices_were_saved_independently_see_skin_settings_for_the_loading_result",
            ));
        }
        if imported.appearance_applied {
            self.taskbar_appearance
                .replace(AppearanceStore::new(&self.data_root).load()?);
            if let Some(window) = self.appearance_window.borrow().as_ref() {
                window.set_settings();
            }
        }
        if imported.ranking_options_applied {
            self.process_ranking_preferences
                .replace(ProcessRankingSettings::load(&self.data_root)?);
            self.refresh_memory(hwnd);
            self.reconcile_taskbar(hwnd);
        }
        if imported.login_applied {
            let settings = LoginSettings::load(&self.data_root)?;
            self.login_settings.set(settings);
            if let Some(window) = self.login_window.borrow().as_ref() {
                window.set_settings(settings);
                let actual = LoginStartup::default()
                    .status(settings, &executable)
                    .map_or_else(
                        |error| {
                            localization::format(
                                "ui.could_not_read_actual_registration_status",
                                &[&error.to_string()],
                            )
                        },
                        |status| status.description().to_owned(),
                    );
                window.status(&localization::format(
                    "ui.imported_sign_in_choice_applied",
                    &[&actual],
                ));
            }
        }
        if imported.skins_applied {
            match self
                .skin_store
                .load()
                .map_err(|e| e.to_string())
                .and_then(|settings| self.apply_skin(settings, false))
            {
                Ok(()) => {}
                Err(error) => {
                    imported.has_failures = true;
                    imported.summary.push_str(&localization::format(
                        "ui.skin_settings_saved_resources_not_applied_choose_an_existing_resource_directory_in_skin",
                        &[&error],
                    ));
                }
            }
        }
        if imported.floating_applied {
            match self.floating_store.load() {
                Ok(settings) => {
                    if let Some(view) = self.floating.borrow().as_ref() {
                        if let Err(error) = view.apply(settings) {
                            imported.has_failures = true;
                            imported.windows_error =
                                imported.windows_error.or(Some(error.code().0));
                            imported.summary.push_str(&localization::format(
                                "ui.floating_settings_saved_but_could_not_apply_them_to_the_current_window",
                                &[&error.to_string()],
                            ));
                        } else {
                            self.floating_activation_pending.set(false);
                        }
                    }
                    if let Err(error) = self.apply_floating_taskbar_visibility(hwnd) {
                        imported.has_failures = true;
                        imported.summary.push_str(&localization::format(
                            "ui.floating_settings_saved_but_taskbar_visibility_was_not_fully_applied",
                            &[&error],
                        ));
                    }
                }
                Err(error) => {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.floating_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        if let Some(settings) = imported.display.take() {
            if let Err(error) = self
                .monitor
                .set_refresh_interval(settings.refresh_interval())
            {
                imported.has_failures = true;
                imported.summary.push_str(&localization::format(
                    "ui.display_settings_saved_but_the_sampling_interval_was_not_applied",
                    &[&error],
                ));
            }
            self.monitor
                .set_cpu_usage_method(settings.cpu_usage_method());
            self.monitor
                .select_disk(settings.disk_device().map(str::to_owned));
            self.display_settings.replace(settings.clone());
            if let Some(controls) = self.settings_controls.borrow().as_ref() {
                controls.set_settings(&settings);
                controls.status(localization::text(
                    "ui.imported_display_settings_applied_and_saved",
                ));
            }
            self.refresh_memory(hwnd);
            self.reconcile_taskbar(hwnd);
        }
        if imported.notifications_applied {
            if let Some(notifications) = self.notifications.borrow().as_ref() {
                if let Err(error) = notifications.reload() {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.alert_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        if imported.updates_applied {
            if let Some(help) = self.help.borrow().as_ref() {
                if let Err(error) = help.reload() {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.update_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        Ok(imported)
    }
    fn refresh_history(&self) {
        if let Some(result) = self.monitor.take_import_result() {
            if let Some(reply) = self.modern_history_import.borrow_mut().take() {
                let _ = reply.send(
                    result
                        .as_ref()
                        .map(|value| value.summary.clone())
                        .map_err(Clone::clone),
                );
            }
            if let Some(window) = self.history_import.borrow().as_ref() {
                window.set_result(&result.map_or_else(
                    |error| {
                        localization::format("ui.import_failed_the_previous_import_and_this_application_s_totals_are_retained", &[&error])
                    },
                    |result| result.summary,
                ));
            }
        }
        for event in self.monitor.history_events() {
            self.record_event(Event {
                level: if event.error.is_some() {
                    Level::Error
                } else {
                    Level::Info
                },
                module: "host_history",
                operation: event.operation,
                result: if event.error.is_some() {
                    "failed"
                } else {
                    "ok"
                },
                windows_error: event.windows_error,
                details: event.error.as_deref().unwrap_or(&event.details),
            });
        }
        if let Some(snapshot) = self.monitor.history_snapshot() {
            if snapshot.error != *self.history_error.borrow() {
                if snapshot.error.is_some() {
                    show_error(&snapshot.status);
                }
                self.history_error.replace(snapshot.error.clone());
            }
            if let Some(history) = self.history.borrow().as_ref() {
                if let Err(error) = history.refresh(&snapshot) {
                    self.windows_failure("refresh history", &error);
                }
                for diagnostic in history.diagnostics() {
                    self.record_event(Event {
                        level: Level::Warning,
                        module: "history_browser",
                        operation: "view",
                        result: "failed",
                        windows_error: diagnostic.windows_error,
                        details: &diagnostic.message,
                    });
                }
            }
        }
    }

    fn selected_taskbar_root(&self, previous: Option<&TaskbarDisplay>) -> Result<HWND, String> {
        let targets = traffic_monitor_rs::taskbar::discover_targets()?;
        let choices = targets.choices();
        if matches!(
            self.display_settings.borrow().taskbar_target(),
            Some(traffic_monitor_rs::taskbar_target::TaskbarTargetPreference::LegacySecondary(_))
        ) {
            if let Some(settings) = self
                .host_settings_store
                .bind_taskbar_target(&choices)
                .map_err(|error| error.to_string())?
            {
                if let Some(controls) = self.settings_controls.borrow().as_ref() {
                    controls.set_settings(&settings);
                }
                self.display_settings.replace(settings);
            }
        }
        if let Some(controls) = self.settings_controls.borrow().as_ref() {
            controls.update_taskbar_targets_with_primary(&choices, targets.primary_device());
        }
        let preference = self
            .display_settings
            .borrow()
            .taskbar_target()
            .cloned()
            .unwrap_or_default();
        Ok(previous.map_or_else(
            || targets.root_for(&preference),
            |view| view.resolve_root(&targets, &preference),
        ))
    }

    fn reconcile_taskbar(&self, hwnd: HWND) {
        let content = self.display_content();
        let result = {
            let mut slot = self.taskbar.borrow_mut();
            if self
                .floating
                .borrow()
                .as_ref()
                .is_some_and(|view| !view.settings().taskbar_visible)
            {
                let released = slot
                    .as_mut()
                    .map_or(Ok(()), |taskbar| taskbar.try_detach().map(|_| ()));
                if released.is_ok() {
                    slot.take();
                }
                released.map(|()| ReconcileOutcome::Unchanged)
            } else {
                self.selected_taskbar_root(slot.as_ref()).and_then(|root| {
                    if let Some(taskbar) = slot.as_mut() {
                        let _ = taskbar.update(content);
                        taskbar.reconcile_to(root)
                    } else {
                        TaskbarDisplay::attach_to(hwnd, content, root).map(|taskbar| {
                            *slot = Some(taskbar);
                            ReconcileOutcome::Recovered
                        })
                    }
                })
            }
        };
        match result {
            Ok(ReconcileOutcome::Unchanged) if self.taskbar_unavailable_since.get().is_none() => {}
            Ok(outcome) => {
                let elapsed = self
                    .taskbar_unavailable_since
                    .take()
                    .map(|start| start.elapsed());
                let status = self.taskbar.borrow().as_ref().map(TaskbarDisplay::status);
                self.record_event(Event {
                    level: Level::Info,
                    module: "taskbar",
                    operation: "reconcile",
                    result: if outcome == ReconcileOutcome::Recovered || elapsed.is_some() {
                        "recovered"
                    } else {
                        "layout_changed"
                    },
                    windows_error: None,
                    details: &format!(
                        "outcome={outcome:?} since_unavailable_ms={:?} status={status:?}",
                        elapsed.map(|duration| duration.as_millis())
                    ),
                });
                self.taskbar_result
                    .replace(format!("{outcome:?}: {status:?}"));
            }
            Err(error) => {
                if self.taskbar_unavailable_since.get().is_none() {
                    self.taskbar_unavailable_since
                        .set(Some(std::time::Instant::now()));
                }
                let details = format!("reconcile failed: {error}");
                if *self.taskbar_result.borrow() != details {
                    self.record_event(Event {
                        level: Level::Warning,
                        module: "taskbar",
                        operation: "reconcile",
                        result: "pending",
                        windows_error: None,
                        details: &details,
                    });
                    self.taskbar_result.replace(details);
                }
            }
        }
        self.reconcile_tray(hwnd);
    }

    fn poll_updates(&self) {
        let Some(help) = self.help.borrow().as_ref().map(HelpWindow::poll) else {
            return;
        };
        for status in help {
            let (level, result) = match &status {
                UpdateStatus::SourceUnconfigured => (Level::Info, "source_unconfigured"),
                UpdateStatus::Latest => (Level::Info, "latest"),
                UpdateStatus::NewVersion { .. } => (Level::Info, "new_version"),
                UpdateStatus::Unavailable { .. } => (Level::Warning, "unavailable"),
            };
            self.record_event(Event {
                level,
                module: "updates",
                operation: "check_release",
                result,
                windows_error: None,
                details: &status.display_text(),
            });
        }
    }
    fn windows_failure(&self, operation: &str, error: &windows::core::Error) {
        self.record_event(Event {
            level: Level::Error,
            module: "desktop",
            operation,
            result: "failed",
            windows_error: Some(error.code().0),
            details: &error.to_string(),
        });
        self.failure.replace(Some(format!("{operation}: {error}")));
    }

    fn failure(&self, operation: &str, error: impl std::fmt::Display) {
        self.record_event(Event {
            level: Level::Error,
            module: "desktop",
            operation,
            result: "failed",
            windows_error: None,
            details: &error.to_string(),
        });
        self.failure.replace(Some(format!("{operation}: {error}")));
    }

    fn record_event(&self, event: Event<'_>) {
        if let Err(error) = self.run_log.borrow_mut().record(event) {
            self.failure
                .replace(Some(format!("write diagnostic: {error}")));
        }
    }

    fn record_metric_transition<T>(
        &self,
        operation: &str,
        previous: Option<&Reading<T>>,
        current: &Reading<T>,
    ) {
        let unchanged = match (previous, current) {
            (Some(Reading::Sampling), Reading::Sampling)
            | (Some(Reading::Available(_)), Reading::Available(_)) => true,
            (Some(Reading::Unavailable(old)), Reading::Unavailable(new)) => old == new,
            _ => false,
        };
        if unchanged {
            return;
        }
        let (level, result, windows_error, details) = match current {
            Reading::Sampling => (
                Level::Info,
                "sampling",
                None,
                localization::text("ui.establishing_a_new_counter_baseline"),
            ),
            Reading::Available(_) => (
                Level::Info,
                "available",
                None,
                localization::text("ui.a_valid_interval_sample_is_established"),
            ),
            Reading::Unavailable(error) => (
                Level::Warning,
                "unavailable",
                error.windows_error,
                error.message.as_str(),
            ),
        };
        self.record_event(Event {
            level,
            module: "base_monitor",
            operation,
            result,
            windows_error,
            details,
        });
    }

    fn record_metric_changes(&self, current: &BaseSnapshot) {
        let previous = self.snapshot.borrow();
        if previous
            .as_ref()
            .is_none_or(|old| old.disk.devices != current.disk.devices)
        {
            let details = current
                .disk
                .devices
                .iter()
                .map(|device| {
                    device.identity_error.as_ref().map_or_else(
                        || device.instance.clone(),
                        |error| format!("{}: {error}", device.instance),
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            self.record_event(Event {
                level: Level::Info,
                module: "base_monitor",
                operation: "disk_devices",
                result: "updated",
                windows_error: current.disk.devices.iter().find_map(|device| {
                    device
                        .identity_error
                        .as_ref()
                        .and_then(|error| error.windows_error)
                }),
                details: &details,
            });
        }
        if previous.as_ref().is_none_or(|old| {
            old.selection != current.selection
                || old.effective_interfaces != current.effective_interfaces
        }) {
            self.record_event(Event {
                level: Level::Info,
                module: "base_monitor",
                operation: "network_selection",
                result: "applied",
                windows_error: None,
                details: &current.selection_text(),
            });
        }
        self.record_metric_transition(
            "network_sample",
            previous.as_ref().map(|s| &s.network),
            &current.network,
        );
        self.record_metric_transition(
            "cpu_sample",
            previous.as_ref().map(|s| &s.cpu_percent),
            &current.cpu_percent,
        );
        self.record_metric_transition(
            "gpu_sample",
            previous.as_ref().map(|s| &s.gpu.percent),
            &current.gpu.percent,
        );
        self.record_metric_transition(
            "disk_sample",
            previous.as_ref().map(|s| &s.disk.percent),
            &current.disk.percent,
        );
        self.record_metric_transition(
            "cpu_frequency_sample",
            previous.as_ref().map(|s| &s.cpu_frequency_ghz),
            &current.cpu_frequency_ghz,
        );
    }

    fn toggle_debug(&self, hwnd: HWND) {
        // SAFETY: the checkbox is owned by this UI thread, and BM_GETCHECK has no pointers.
        let enabled =
            unsafe { SendMessageW(self.debug_checkbox.get(), BM_GETCHECK, None, None) }.0 == 1;
        let result = self.run_log.borrow_mut().set_debug(enabled);
        if let Err(error) = result {
            let previous = self.run_log.borrow().debug_enabled();
            // SAFETY: same live checkbox; BM_SETCHECK takes an integer state only.
            unsafe {
                SendMessageW(
                    self.debug_checkbox.get(),
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(previous))),
                    None,
                )
            };
            let message = wide(&localization::format(
                "ui.could_not_save_detailed_debugging_settings",
                &[&error.to_string()],
            ));
            // SAFETY: no state borrow crosses the modal message box.
            unsafe {
                MessageBoxW(
                    Some(hwnd),
                    PCWSTR(message.as_ptr()),
                    TITLE,
                    MB_OK | MB_ICONERROR,
                )
            };
        }
    }

    fn open_logs(&self, hwnd: HWND) {
        let directory = self
            .run_log
            .borrow()
            .path()
            .parent()
            .expect("log has a directory")
            .to_owned();
        let path = wide(&directory.to_string_lossy());
        // SAFETY: opens the app's own directory through the shell; strings live through the call.
        let result = unsafe {
            ShellExecuteW(
                Some(hwnd),
                w!("open"),
                PCWSTR(path.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        }
        .0 as isize;
        let failed = result <= 32;
        self.record_event(Event {
            level: if failed { Level::Error } else { Level::Info },
            module: "desktop",
            operation: "open_log_directory",
            result: if failed { "failed" } else { "ok" },
            windows_error: if failed {
                i32::try_from(result).ok()
            } else {
                None
            },
            details: &directory.to_string_lossy(),
        });
        if failed {
            show_error(localization::text(
                "ui.could_not_open_the_log_folder_copy_the_current_log_path_to_locate_it",
            ));
        }
    }

    fn show_crash_details(&self, hwnd: HWND) {
        let log = self.run_log.borrow();
        let directory = log
            .path()
            .parent()
            .expect("log has a directory")
            .join("crashes");
        let message = wide(&localization::format(
            "ui.current_run_build_current_log_crash_artifacts_up_to_16_events_and_matching_dumps_are_ret",
            &[
                log.run_id(),
                BUILD_ID,
                &log.path().display().to_string(),
                &directory.display().to_string(),
            ],
        ));
        drop(log);
        // SAFETY: owned UTF-16 message lives across the synchronous dialog; no state borrow crosses it.
        unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), TITLE, MB_OK);
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep one snapshot refresh and its native control updates together"
    )]
    fn refresh_memory(&self, hwnd: HWND) {
        self.poll_modern_import(hwnd);
        self.refresh_geo_updates();
        self.refresh_process_ranking();
        self.refresh_history();
        let Some((publication, snapshot)) = self.monitor.snapshot_observation() else {
            return;
        };
        if self.snapshot_publication.replace(Some(publication)) != Some(publication) {
            self.display_observation
                .set(self.display_observation.get().wrapping_add(1));
        }
        // Observe actual base selection transitions as well as explicit combo commands.
        // Repeated old snapshots must not revert a newly queued user selection.
        if self.process_base_selection.replace(snapshot.selection) != snapshot.selection {
            self.process_monitor
                .handle()
                .select_network(snapshot.selection);
        }
        self.record_metric_changes(&snapshot);
        if let Some(settings) = self.settings_controls.borrow().as_ref() {
            settings.update_gpu(&snapshot.gpu);
            settings.update_disk(&snapshot.disk);
        }
        if let Some(details) = self.network_details.borrow().as_ref() {
            details.update(&snapshot);
            for error in details.diagnostics() {
                self.record_event(Event {
                    level: Level::Warning,
                    module: "network_details",
                    operation: "read",
                    result: "unavailable",
                    windows_error: error.windows_error,
                    details: &error.message,
                });
            }
        }
        self.memory_reading.set(snapshot.memory);
        self.refresh_notifications(hwnd);
        let texts = [
            snapshot.network_text(),
            snapshot.cpu_text(),
            snapshot.selection_text(),
            localization::format(
                "ui.target_interval_ms_current_interval_1_kib_1024_bytes",
                &[
                    &self.display_settings.borrow().refresh_ms().to_string(),
                    &snapshot.interval.map_or_else(
                        || localization::text("ui.waiting_for_the_next_sample").into(),
                        |d| localization::format("ui.s", &[&format!("{:.2}", d.as_secs_f64())]),
                    ),
                ],
            ),
        ];
        for (label, text) in self.metric_labels.get().into_iter().zip(texts) {
            let _ = update_metric_label(label, &text);
        }
        let mut items = vec![
            (
                NetworkSelection::Automatic,
                localization::text("ui.automatic_prefer_the_ipv4_external_route").into(),
            ),
            (
                NetworkSelection::All,
                localization::text("ui.all_interfaces_no_loopback_may_include_virtual_adapters")
                    .into(),
            ),
        ];
        items.extend(snapshot.interfaces.iter().map(|i| {
            (
                NetworkSelection::Interface(i.id),
                format!(
                    "{}{}",
                    i.name,
                    if i.connected {
                        ""
                    } else {
                        localization::text("ui.disconnected_2")
                    }
                ),
            )
        }));
        if let NetworkSelection::Interface(id) = snapshot.selection {
            if !items
                .iter()
                .any(|(selection, _)| *selection == snapshot.selection)
            {
                items.push((
                    snapshot.selection,
                    localization::format("ui.removed_interface", &[&id.to_string()]),
                ));
            }
        }
        if *self.connection_items.borrow() != items {
            // SAFETY: combo is this thread's live child; SendMessage copies each string synchronously.
            unsafe {
                SendMessageW(self.connection_choice.get(), CB_RESETCONTENT, None, None);
                for (_, name) in &items {
                    let name = wide(name);
                    SendMessageW(
                        self.connection_choice.get(),
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(name.as_ptr() as isize)),
                    );
                }
                let selected = items
                    .iter()
                    .position(|(selection, _)| *selection == snapshot.selection)
                    .unwrap_or(0);
                SendMessageW(
                    self.connection_choice.get(),
                    CB_SETCURSEL,
                    Some(WPARAM(selected)),
                    None,
                );
            }
            self.connection_items.replace(items);
        }
        self.snapshot.replace(Some(snapshot));
        if let Some(window) = self.appearance_window.borrow().as_ref() {
            window.refresh(
                &self.display_settings.borrow(),
                self.snapshot.borrow().as_ref(),
                self.today_bytes(LocalDate::now()),
                self.display_observation.get(),
                ThemeState::read(),
            );
        }
        if let Some(view) = self.floating.borrow().as_ref() {
            if let Err(error) = view.update(self.floating_content()) {
                self.windows_failure("floating_update", &error);
            }
        }
        if let Some(taskbar) = self.taskbar.borrow().as_ref() {
            // The module retains this snapshot even while Explorer's child is gone. The separate
            // reconciliation timer records outage/recovery transitions without per-sample errors.
            if let Err(error) = taskbar.update(self.display_content()) {
                if !error.contains("child no longer exists") {
                    let details = format!("update failed: {error}");
                    if *self.taskbar_result.borrow() != details {
                        self.record_event(Event {
                            level: Level::Error,
                            module: "taskbar",
                            operation: "update",
                            result: "failed",
                            windows_error: None,
                            details: &details,
                        });
                        self.taskbar_result.replace(details);
                    }
                }
            }
        }
        self.record_event(Event {
            level: Level::Debug,
            module: "desktop",
            operation: "refresh",
            result: "ok",
            windows_error: None,
            details: &self.memory_reading.get().display_text(),
        });
        if let Err(error) = update_metric_label(
            self.memory_label.get(),
            &self.memory_reading.get().display_text(),
        ) {
            self.windows_failure("SetWindowTextW", &error);
        }
        if self.tray.get().present() {
            let data = self.tray_data(hwnd);
            // SAFETY: updates only this window's registered icon with an owned UTF-16 tooltip.
            if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.as_bool() {
                // Explorer can disappear before TaskbarCreated arrives. Keep the failed update
                // in diagnostics, but do not turn a recoverable shell outage into an exit error.
                self.record_event(Event {
                    level: Level::Error,
                    module: "desktop",
                    operation: "tray_tooltip",
                    result: "failed",
                    windows_error: None,
                    details: "Shell_NotifyIconW(NIM_MODIFY) returned false",
                });
            }
        }
    }

    fn tray_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>())
                .expect("notify icon structure fits DWORD"),
            hWnd: hwnd,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: self
                .tray
                .get()
                .icon()
                .and_then(|index| self.tray_icons.as_ref().and_then(|icons| icons.get(index)))
                .unwrap_or(self.icon),
            ..Default::default()
        };
        let tip = wide(&format!(
            "TrafficMonitor Rust\n{}\n{}\n{}",
            self.snapshot.borrow().as_ref().map_or_else(
                || localization::text("ui.network_sampling").into(),
                BaseSnapshot::network_text
            ),
            self.snapshot.borrow().as_ref().map_or_else(
                || localization::text("ui.cpu_sampling").into(),
                BaseSnapshot::cpu_text
            ),
            self.memory_reading.get().display_text(),
        ));
        for (destination, source) in data.szTip.iter_mut().take(127).zip(tip) {
            *destination = source;
        }
        data
    }

    fn remove_tray(&self, hwnd: HWND) {
        if self.tray.get().present() {
            let data = self.tray_data(hwnd);
            // SAFETY: only the notification icon registered for this window/ID is removed.
            if unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) }.as_bool() {
                self.tray.set(TrayRegistration::default());
            } else {
                self.record_tray_error(
                    "Shell_NotifyIconW(NIM_DELETE) returned false during shutdown",
                );
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep native resource setup, message loop and teardown in lifetime order"
)]
pub fn run() -> Result<(), Box<dyn Error>> {
    let data = UserData::open()?;
    run_with_data(&data)
}

/// Runs the desktop with an explicit independent data root.
pub fn run_with_data(data: &UserData) -> Result<(), Box<dyn Error>> {
    let run_log = Rc::new(RefCell::new(RunLog::start(data)?));
    {
        let mut log = run_log.borrow_mut();
        let result = crashes::install(CrashConfig::new(
            data.root().join("logs").join("crashes"),
            "desktop",
            log.run_id(),
            log.path().to_owned(),
        ));
        log.record(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "crashes",
            operation: "install",
            result: if result.is_ok() { "ok" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result.map_or_else(
                |error| error.to_string(),
                |()| {
                    "panic/native handlers ready; artifacts=logs/crashes; retention=16 events"
                        .into()
                },
            ),
        })?;
    }
    let result = run_desktop(data, &run_log);
    if let Err(error) = &result {
        let windows_error = error
            .downcast_ref::<windows::core::Error>()
            .map(|error| error.code().0)
            .or_else(|| {
                error
                    .downcast_ref::<std::io::Error>()
                    .and_then(std::io::Error::raw_os_error)
            });
        run_log.borrow_mut().record(Event {
            level: Level::Error,
            module: "desktop",
            operation: "run",
            result: "failed",
            windows_error,
            details: &error.to_string(),
        })?;
    } else {
        run_log.borrow_mut().normal_exit()?;
    }
    result
}

#[allow(
    clippy::too_many_lines,
    reason = "native resource setup and lifetime-ordered teardown"
)]
fn run_desktop(data: &UserData, run_log: &Rc<RefCell<RunLog>>) -> Result<(), Box<dyn Error>> {
    let promotion = HostSettingsStore::new(data).promote_retained_language();
    let _ = run_log.borrow_mut().record(Event {
        level: if promotion.is_err() {
            Level::Error
        } else {
            Level::Info
        },
        module: "localization",
        operation: "promote_retained_language",
        result: if promotion.is_err() {
            "failed"
        } else {
            "checked"
        },
        windows_error: promotion
            .as_ref()
            .err()
            .and_then(std::io::Error::raw_os_error),
        details: &format!("{promotion:?}"),
    });
    let system = localization::system_language().unwrap_or_else(|error| {
        let _ = run_log.borrow_mut().record(Event {
            level: Level::Warning,
            module: "localization",
            operation: "read_system_language",
            result: "fallback",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        });
        "zh-CN".into()
    });
    let session =
        LanguageSession::start(&LanguageStore::new(data.root()), &system).unwrap_or_else(|error| {
            let _ = run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "localization",
                operation: "load_settings",
                result: "fallback",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
            LanguageSession::chinese_fallback()
        });
    localization::initialize(session)?;
    let process_promotion = HostSettingsStore::new(data).promote_retained_process_display();
    let process_promotion_status = match process_promotion {
        Ok(true) => {
            localization::text("ui.previously_retained_process_taskbar_choices_applied").to_owned()
        }
        Ok(false) => String::new(),
        Err(error) => {
            let _ = run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "host_settings",
                operation: "promote_process_display",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
            localization::format(
                "ui.could_not_apply_retained_process_taskbar_choices",
                &[&error.to_string()],
            )
        }
    };
    // Resolve the older process-selection receipt before annotating its shared plugin-ID entry.
    let ranking_promotion = HostSettingsStore::new(data).promote_retained_ranking_options();
    run_log.borrow_mut().record(Event {
        level: if ranking_promotion.is_err() {
            Level::Error
        } else {
            Level::Info
        },
        module: "process_ranking",
        operation: "promote_retained_options",
        result: match &ranking_promotion {
            Ok(true) => "applied",
            Ok(false) => "unchanged",
            Err(_) => "failed",
        },
        windows_error: ranking_promotion
            .as_ref()
            .err()
            .and_then(std::io::Error::raw_os_error),
        details: &ranking_promotion.map_or_else(
            |error| error.to_string(),
            |applied| format!("previous authorized host snapshot; applied={applied}"),
        ),
    })?;
    let promotion = HostSettingsStore::new(data).promote_retained_login();
    if let Err(ref error) = promotion {
        run_log.borrow_mut().record(Event {
            level: Level::Error,
            module: "login",
            operation: "promote_retained",
            result: "failed",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        })?;
    }
    let (login_settings,mut login_status) = match LoginSettings::load(data.root()) {
        Ok(settings)=>(settings,localization::text("ui.settings_loaded_only_apply_and_save_changes_the_current_user_s_sign_in_entry_save_again").to_owned()),
        Err(error)=>{run_log.borrow_mut().record(Event {level:Level::Error,module:"login",operation:"load_settings",result:"failed",windows_error:error.raw_os_error(),details:&error.to_string()})?;(LoginSettings::default(),localization::format("ui.read_failed_process_monitoring_stays_off_and_the_original_file_is_retained", &[&error.to_string()]))}
    };
    let registration = std::env::current_exe()
        .and_then(|executable| LoginStartup::default().status(login_settings, &executable));
    let actual = registration.as_ref().map_or_else(
        |error| {
            localization::format(
                "ui.the_actual_sign_in_registration_status_is_unavailable",
                &[&error.to_string()],
            )
        },
        |status| status.description().to_owned(),
    );
    if let Err(ref error) = registration {
        run_log.borrow_mut().record(Event {
            level: Level::Warning,
            module: "login",
            operation: "query_registration",
            result: "failed",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        })?;
    }
    login_status.push_str("\r\n");
    login_status.push_str(&actual);
    run_log.borrow_mut().record(Event {level:Level::Info,module:"login",operation:"startup_preferences",result:"loaded",windows_error:None,details:&format!("login_launch={} collection_enabled={} desired_startup={} actual_registration={actual}; login registration is changed only by explicit settings or confirmed import",std::env::args_os().any(|arg|arg=="--login-startup"),login_settings.process_monitoring_enabled,login_settings.login_startup_enabled)})?;
    let promotion = HostSettingsStore::new(data).promote_retained_disk_display();
    run_log.borrow_mut().record(Event {
        level: if promotion.is_err() {
            Level::Error
        } else {
            Level::Info
        },
        module: "settings",
        operation: "promote_retained_disk_display",
        result: match &promotion {
            Ok(true) => "applied",
            Ok(false) => "unchanged",
            Err(_) => "failed",
        },
        windows_error: promotion
            .as_ref()
            .err()
            .and_then(traffic_monitor_rs::host_settings::windows_error),
        details: &promotion.as_ref().err().map_or_else(
            || localization::text("ui.only_retained_values_are_applied_newer_changes_are_protected_by_the_import_receipt").into(),
            ToString::to_string,
        ),
    })?;
    let host_settings_store = HostSettingsStore::new(data);
    let appearance_promotion = host_settings_store.promote_retained_appearance();
    run_log.borrow_mut().record(Event {
        level: if appearance_promotion.is_err() {
            Level::Error
        } else {
            Level::Info
        },
        module: "taskbar_appearance",
        operation: "promote_retained",
        result: match appearance_promotion.as_ref() {
            Ok(true) => "applied",
            Ok(false) => "unchanged",
            Err(_) => "failed",
        },
        windows_error: appearance_promotion
            .as_ref()
            .err()
            .and_then(traffic_monitor_rs::host_settings::windows_error),
        details: &format!("{appearance_promotion:?}"),
    })?;
    for (operation, promotion) in [
        (
            "promote_retained_taskbar_target",
            host_settings_store.promote_retained_taskbar_target(),
        ),
        (
            "promote_retained_total_today_display",
            host_settings_store.promote_retained_total_today_display(),
        ),
        (
            "promote_retained_total_today_appearance",
            host_settings_store.promote_retained_total_today_appearance(),
        ),
    ] {
        run_log.borrow_mut().record(Event {
            level: if promotion.is_err() {
                Level::Error
            } else {
                Level::Info
            },
            module: "host_settings",
            operation,
            result: match &promotion {
                Ok(true) => "applied",
                Ok(false) => "unchanged",
                Err(_) => "failed",
            },
            windows_error: promotion
                .as_ref()
                .err()
                .and_then(traffic_monitor_rs::host_settings::windows_error),
            details: &format!("{promotion:?}"),
        })?;
    }
    let taskbar_appearance = match AppearanceStore::new(data.root()).load() {
        Ok(appearance) => appearance,
        Err(error) => {
            run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "taskbar_appearance",
                operation: "load",
                result: "failed",
                windows_error: traffic_monitor_rs::history::windows_error(&error),
                details: &error.to_string(),
            })?;
            Appearance::default()
        }
    };
    let skin_store = SkinSettingsStore::new(data.root());
    let skin_theme_store = SkinThemeStore::new(data.root());
    let skin_theme_promotion = host_settings_store.promote_retained_skin_themes();
    let skin_theme_loaded = skin_theme_promotion.and_then(|_| skin_theme_store.load());
    let (skin_theme, skin_theme_error) = match skin_theme_loaded {
        Ok(settings) => (settings, None),
        Err(error) => (
            SkinThemeSettings::default(),
            Some(localization::format(
                "ui.theme_skin_settings_could_not_be_read_or_activated",
                &[&error.to_string()],
            )),
        ),
    };
    let skin_initial_error = host_settings_store.promote_retained_skins().err().map(|e| {
        localization::format(
            "ui.could_not_activate_the_retained_skin_settings",
            &[&e.to_string()],
        )
    });
    let (skin_settings, skin_initial_error) = match skin_store.load() {
        Ok(settings) => (settings, skin_initial_error),
        Err(e) => (
            SkinSettings::default(),
            Some(localization::format(
                "ui.could_not_read_skin_settings",
                &[&e.to_string()],
            )),
        ),
    };
    let skin_initial_error = skin_initial_error.or(skin_theme_error);
    let floating_activation_pending = match host_settings_store.promote_retained_floating() {
        Ok(true) => {
            run_log.borrow_mut().record(Event {
                level: Level::Info,
                module: "host_settings",
                operation: "activate_retained_floating",
                result: "applied",
                windows_error: None,
                details: "previously authorized retained floating preferences activated",
            })?;
            false
        }
        Ok(false) => false,
        Err(error) => {
            run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "host_settings",
                operation: "activate_retained_floating",
                result: "failed",
                windows_error: traffic_monitor_rs::host_settings::windows_error(&error),
                details: &error.to_string(),
            })?;
            true
        }
    };
    let floating_store = FloatingSettingsStore::new(data.root());
    let floating_settings = floating_store.load().unwrap_or_else(|error| {
        let _ = run_log.borrow_mut().record(Event {
            level: Level::Error,
            module: "floating",
            operation: "load_settings",
            result: "failed",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        });
        traffic_monitor_rs::floating::FloatingSettings::default()
    });
    let settings_store = SettingsStore::new(data);
    let (display_settings, mut settings_status) = match settings_store.load() {
        Ok(loaded) => {
            let result = if loaded.used_defaults {
                "defaults"
            } else {
                "ok"
            };
            run_log.borrow_mut().record(Event {
                level: Level::Info,
                module: "settings",
                operation: "load_display",
                result,
                windows_error: None,
                details: &settings_store.path().display().to_string(),
            })?;
            (
                loaded.settings,
                if loaded.used_defaults {
                    localization::text("ui.first_run_using_default_settings").into()
                } else {
                    localization::text("ui.saved_display_settings_restored").into()
                },
            )
        }
        Err(error) => {
            run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "settings",
                operation: "load_display",
                result: "failed",
                windows_error: error.windows_error,
                details: &error.to_string(),
            })?;
            (
                DisplaySettings::default(),
                localization::format(
                    "ui.read_failed_using_defaults_and_retaining_the_original_file",
                    &[&error.to_string()],
                ),
            )
        }
    };
    if !process_promotion_status.is_empty() {
        let _ = write!(settings_status, "\r\n{process_promotion_status}");
    }
    let monitor = MonitorWorker::start_with_history(data.root().to_path_buf())?;
    monitor.set_refresh_interval(display_settings.refresh_interval())?;
    monitor.set_cpu_usage_method(display_settings.cpu_usage_method());
    monitor.select_gpu(display_settings.gpu_device().map(str::to_owned));
    monitor.select_disk(display_settings.disk_device().map(str::to_owned));
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: u32::try_from(size_of::<OSVERSIONINFOW>())
            .expect("version structure fits DWORD"),
        ..Default::default()
    };
    // SAFETY: version is writable and contains the required size. Our manifest declares Windows 10 compatibility.
    match unsafe { GetVersionExW(&raw mut version) } {
        Ok(()) => run_log.borrow_mut().record(Event {
            level: Level::Info,
            module: "desktop",
            operation: "environment",
            result: "ok",
            windows_error: None,
            details: &format!(
                "Windows {}.{}.{} arch={}",
                version.dwMajorVersion,
                version.dwMinorVersion,
                version.dwBuildNumber,
                std::env::consts::ARCH
            ),
        })?,
        Err(error) => run_log.borrow_mut().record(Event {
            level: Level::Error,
            module: "desktop",
            operation: "environment",
            result: "failed",
            windows_error: Some(error.code().0),
            details: &error.to_string(),
        })?,
    }
    // SAFETY: requesting this process module and system shared icon/cursor requires no ownership transfer.
    let (instance, icon, cursor) = unsafe {
        (
            HINSTANCE(GetModuleHandleW(None)?.0),
            LoadIconW(None, IDI_APPLICATION)?,
            LoadCursorW(None, IDC_ARROW)?,
        )
    };
    let (popup, tray_menu) = create_desktop_menu()?;
    // SAFETY: registration copies the stable message string.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if taskbar_created == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    let (ranking_preferences, ranking_preferences_error) =
        match ProcessRankingSettings::load(data.root()) {
            Ok(settings) => (settings, None),
            Err(error) => (ProcessRankingSettings::default(), Some(error)),
        };
    let geo_updates = traffic_monitor_rs::geolocation::update::GeoUpdateSettings::load(data.root())
        .and_then(|settings| {
            traffic_monitor_rs::geolocation::update::GeoUpdateManager::start(
                data.root().to_path_buf(),
                settings,
            )
        });
    let geo_update_error = geo_updates
        .as_ref()
        .err()
        .map(|error| (error.to_string(), error.raw_os_error()));
    let tray_initial = host_settings_store
        .promote_retained_tray()
        .and_then(|_| TrayStore::new(data.root()).load());
    let tray_settings = match tray_initial {
        Ok(settings) => settings,
        Err(error) => {
            run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "tray",
                operation: "load_preferences",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            })?;
            settings_status.push_str(&localization::format(
                "ui.tray_settings_could_not_be_read_using_defaults_and_preserving_the_original_file",
                &[&error.to_string()],
            ));
            TraySettings::default()
        }
    };
    let tray_icons = match TrayIcons::load() {
        Ok(icons) => Some(icons),
        Err(error) => {
            let _ = run_log.borrow_mut().record(Event {
                level: Level::Error,
                module: "tray",
                operation: "load_icons",
                result: "failed",
                windows_error: None,
                details: &error,
            });
            settings_status.push_str(&localization::format(
                "ui.tray_icon_resources_could_not_be_loaded",
                &[&error],
            ));
            None
        }
    };
    if let Err(error) = host_settings_store.promote_retained_shortcuts() {
        show_error(&localization::format(
            "ui.retained_double_click_actions_could_not_be_applied",
            &[&error.to_string()],
        ));
    }
    let state = Box::new(WindowState {
        shortcut_window: RefCell::new(None),
        skin_window: RefCell::new(None),
        skin_store,
        skin_settings: RefCell::new(skin_settings),
        skin_theme: RefCell::new(skin_theme),
        skin_theme_store,
        process_ranking: RefCell::new(None),
        process_ranking_model: Rc::new(RefCell::new(ProcessRanking::default())),
        process_ranking_preferences: Rc::new(RefCell::new(ranking_preferences)),
        process_ranking_revision: Cell::new(u64::MAX),
        process_details: RefCell::new(None),
        geo_database_window: RefCell::new(None),
        geo_updates: Rc::new(RefCell::new(geo_updates.ok())),
        geo_last_status: RefCell::new(None),
        process_details_model: Rc::new(RefCell::new(
            traffic_monitor_rs::process_details::ProcessDetailsModel::default(),
        )),
        process_details_revision: Cell::new(u64::MAX),
        process_monitor:
            traffic_monitor_rs::process_monitor::ProcessMonitorController::start_with_history(
                data.root().to_path_buf(),
            )?,
        login_window: RefCell::new(None),
        language_window: RefCell::new(None),
        login_settings: Cell::new(login_settings),
        data_root: data.root().to_path_buf(),
        ending: Cell::new(false),
        process_base_selection: Cell::new(NetworkSelection::Automatic),
        floating: RefCell::new(None),
        floating_store,
        floating_activation_pending: Cell::new(floating_activation_pending),
        notifications: RefCell::new(None),
        history_import: RefCell::new(None),
        process_import: RefCell::new(None),
        host_settings_import: RefCell::new(None),
        host_settings_store,
        display_settings: RefCell::new(display_settings),
        taskbar_appearance: Rc::new(RefCell::new(taskbar_appearance)),
        appearance_window: RefCell::new(None),
        snapshot_publication: Cell::new(None),
        display_observation: Cell::new(0),
        settings_store,
        settings_controls: RefCell::new(None),
        options: RefCell::new(None),
        modern_ui: RefCell::new(None),
        modern_history_import: RefCell::new(None),
        modern_details_settings: RefCell::new(
            traffic_monitor_rs::process_details::ProcessDetailsSettings::load(data.root()).ok(),
        ),
        modern_process_import: RefCell::new(None),
        exit_after_import: Cell::new(false),
        settings_status,
        history: RefCell::new(None),
        history_error: RefCell::new(None),
        help: RefCell::new(None),
        network_details: RefCell::new(None),
        run_log: Rc::clone(run_log),
        debug_checkbox: Cell::new(HWND::default()),
        memory_label: Cell::new(HWND::default()),
        memory_reading: Cell::new(MemoryReading::Unavailable { error_code: 0 }),
        monitor,
        snapshot: RefCell::new(None),
        connection_choice: Cell::new(HWND::default()),
        connection_items: RefCell::new(Vec::new()),
        metric_labels: Cell::new([HWND::default(); 4]),
        tray: Cell::new(TrayRegistration::default()),
        tray_settings: Cell::new(tray_settings),
        tray_icons,
        tray_menu,
        tray_error: RefCell::new(None),
        shell_revision: Cell::new(0),
        failure: RefCell::new(None),
        popup: popup.0,
        icon,
        taskbar_created,
        taskbar: RefCell::new(None),
        taskbar_result: RefCell::new(String::new()),
        taskbar_unavailable_since: Cell::new(None),
    });
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        hIcon: icon,
        hCursor: cursor,
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
        ..Default::default()
    };
    // SAFETY: class and callback have static identifiers and remain valid throughout the loop.
    if unsafe { RegisterClassW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: Box keeps state at a stable address until after window destruction; WM_NCDESTROY clears it.
    let window = DesktopWindow(unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            PCWSTR(wide(localization::text("ui.trafficmonitor_options")).as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            640,
            None,
            None,
            Some(instance),
            Some((&raw const *state).cast()),
        )?
    });
    state
        .process_monitor
        .handle()
        .select_network(NetworkSelection::Automatic);
    state
        .process_monitor
        .handle()
        .request_collection(login_settings.process_monitoring_enabled);
    state.login_window.replace(Some(LoginWindow::create(
        window.0,
        login_settings,
        &login_status,
    )?));
    state.floating.replace(Some(FloatingWindow::create_deferred(
        window.0,
        floating_settings,
        state.display_content(),
    )?));
    state
        .skin_window
        .replace(Some(SkinWindow::create(window.0)?));
    let initial_skin = state.skin_settings.borrow().clone();
    let initial_error = skin_initial_error.or_else(|| state.apply_skin(initial_skin, false).err());
    if let Some(error) = initial_error {
        state.failure("skin_restore", &error);
        if let Some(view) = state.skin_window.borrow().as_ref() {
            view.set_theme(&state.skin_theme.borrow());
            view.result(&localization::format(
                "ui.continuing_with_the_default_appearance_select_the_skin_folder_again_if_needed",
                &[&error],
            ));
        }
    }
    if let Some(view) = state.floating.borrow().as_ref() {
        view.present()?;
    }
    match if state
        .floating
        .borrow()
        .as_ref()
        .is_some_and(|view| view.settings().taskbar_visible)
    {
        state
            .selected_taskbar_root(None)
            .and_then(|root| TaskbarDisplay::attach_to(window.0, state.display_content(), root))
    } else {
        Err(localization::text("ui.taskbar_monitoring_was_hidden_by_the_user").into())
    } {
        Ok(taskbar) => {
            state
                .taskbar_result
                .replace(format!("attached: {:?}", taskbar.status()?));
            state.taskbar.replace(Some(taskbar));
        }
        Err(error) => {
            state
                .taskbar_result
                .replace(localization::format("ui.not_attached", &[&error]));
        }
    }
    state.record_event(Event {
        level: if state.taskbar.borrow().is_some() {
            Level::Info
        } else {
            Level::Error
        },
        module: "taskbar",
        operation: "attach",
        result: if state.taskbar.borrow().is_some() {
            "ok"
        } else {
            "failed"
        },
        windows_error: None,
        details: &state.taskbar_result.borrow(),
    });
    state.help.replace(Some(HelpWindow::create(
        window.0,
        data.root().to_path_buf(),
    )?));
    state
        .network_details
        .replace(Some(NetworkDetailsWindow::create(window.0)?));
    state
        .process_details
        .replace(Some(Rc::new(ProcessDetailsWindow::create(
            window.0,
            data.root().to_path_buf(),
            Rc::clone(&state.process_details_model),
            state.process_monitor.handle(),
        )?)));
    if let Some(details) = state.process_details.borrow().as_ref() {
        details.set_log(Rc::clone(&state.run_log));
        details.set_geo_updates(Rc::clone(&state.geo_updates));
    }
    let geo_window = GeoDatabaseWindow::create(
        window.0,
        data.root().to_path_buf(),
        Rc::clone(&state.geo_updates),
    )?;
    geo_window.set_log(Rc::clone(&state.run_log));
    if let Some((error, code)) = geo_update_error {
        geo_window.result(&localization::format(
            "ui.could_not_initialize_the_updater",
            &[&error],
        ));
        state.record_event(Event {
            level: Level::Warning,
            module: "geolocation-updates",
            operation: "start",
            result: "failed",
            windows_error: code,
            details: &error,
        });
    }
    state.geo_database_window.replace(Some(Rc::new(geo_window)));
    state.history.replace(Some(HistoryWindow::create_with_root(
        window.0,
        data.root().to_path_buf(),
    )?));
    state.notifications.replace(Some(NotificationWindow::create(
        window.0,
        data.root().to_path_buf(),
    )?));
    state
        .history_import
        .replace(Some(HistoryImportWindow::create(window.0)?));
    state
        .process_import
        .replace(Some(ProcessImportWindow::create(window.0)?));
    state
        .host_settings_import
        .replace(Some(HostSettingsWindow::create(window.0)?));
    state
        .process_ranking
        .replace(Some(Rc::new(ProcessRankingWindow::create(
            window.0,
            Rc::clone(&state.process_ranking_model),
            Rc::clone(&state.process_ranking_preferences),
            data.root().to_path_buf(),
        )?)));
    if let Some(error) = ranking_preferences_error {
        state.record_event(Event {
            level: Level::Warning,
            module: "process_ranking",
            operation: "load_settings",
            result: "defaults_used",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        });
    }
    if let Some(import_window) = state.host_settings_import.borrow().as_ref() {
        match state.host_settings_store.retained() {
            Ok(Some(snapshot)) => import_window.set_result(&localization::format(
                "ui.previous_import_receipt_independent_snapshot_no_automatic_synchronization",
                &[&snapshot.report()],
            )),
            Ok(None) => {}
            Err(error) => import_window.set_result(&localization::format(
                "ui.could_not_read_the_previous_configuration_import_receipt",
                &[&error.to_string()],
            )),
        }
    }
    state.reconcile_tray(window.0);
    state.record_event(Event {
        level: if state.tray_error.borrow().is_some() {
            Level::Error
        } else {
            Level::Info
        },
        module: "tray",
        operation: "initial_state",
        result: if state.tray_error.borrow().is_some() {
            "failed"
        } else if state.tray.get().present() {
            "visible"
        } else {
            "hidden"
        },
        windows_error: None,
        details: &format!(
            "requested_show={} actual_icon={:?} recovery_protected={}",
            state.tray_settings.get().show,
            state.tray.get().icon(),
            !state.tray_settings.get().show
                && state
                    .tray_settings
                    .get()
                    .effective_visible(state.recovery_access())
        ),
    });
    // SAFETY: window is live, timer ID is private to this window, and no callback is supplied.
    if unsafe { SetTimer(Some(window.0), SAMPLE_TIMER, 250, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: a separate UI timer bounds taskbar discovery/recovery retries to 250 ms.
    if unsafe { SetTimer(Some(window.0), TASKBAR_TIMER, 250, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: same UI owner; the timer observes metadata and never waits for collection.
    if unsafe { SetTimer(Some(window.0), RANKING_TIMER, 100, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: observes the shared admitted process view independently of base sampling/hover.
    if unsafe { SetTimer(Some(window.0), PROCESS_DATA_TIMER, 100, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    let details = wide(&localization::format(
        "ui.diagnostics_detailed_debugging_is_off_by_default_data_folder_current_log_each_log_is_lim",
        &[
            &data.root().display().to_string(),
            &run_log.borrow().path().display().to_string(),
            &run_log.borrow().previous_unfinished_run().map_or_else(
                || {
                    localization::text("ui.closing_this_window_keeps_the_application_running_open_or_exit_it_from_the_taskbar_or_no")
                        .to_owned()
                },
                |run| localization::format("ui.the_previous_run_did_not_record_a_normal_exit_its_cause_is_unknown", &[run]),
            ),
            &if state.taskbar.borrow().is_some() {
                localization::text("ui.attached").to_owned()
            } else {
                state.taskbar_result.borrow().clone()
            },
        ],
    ));
    // SAFETY: child creation uses a live parent and copies the UTF-16 text synchronously.
    unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR(details.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            20,
            230,
            620,
            150,
            Some(window.0),
            Some(HMENU(1002_usize as *mut _)),
            Some(instance),
            None,
        )?;
        let checkbox = create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.detailed_debug_log")).as_ptr()),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            20,
            390,
            200,
            30,
            Some(window.0),
            Some(HMENU(usize::from(DEBUG_CONTROL) as *mut _)),
            Some(instance),
            None,
        )?;
        state.debug_checkbox.set(checkbox);
        SendMessageW(
            checkbox,
            BM_SETCHECK,
            Some(WPARAM(usize::from(run_log.borrow().debug_enabled()))),
            None,
        );
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.open_log_folder")).as_ptr()),
            WS_CHILD | WS_VISIBLE,
            240,
            390,
            180,
            30,
            Some(window.0),
            Some(HMENU(usize::from(LOGS_CONTROL) as *mut _)),
            Some(instance),
            None,
        )?;
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.run_and_crash_evidence")).as_ptr()),
            WS_CHILD | WS_VISIBLE,
            440,
            390,
            180,
            30,
            Some(window.0),
            Some(HMENU(usize::from(CRASHES_CONTROL) as *mut _)),
            Some(instance),
            None,
        )?;
        let build = wide(&localization::format("ui.build", &[BUILD_ID]));
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.host_double_click_actions_2")).as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            20,
            490,
            240,
            32,
            Some(window.0),
            Some(HMENU(usize::from(OPEN_SHORTCUTS) as *mut _)),
            Some(instance),
            None,
        )?;
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR(build.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            20,
            435,
            620,
            40,
            Some(window.0),
            Some(HMENU(1005_usize as *mut _)),
            Some(instance),
            None,
        )?;
        if let Some(controls) = state.settings_controls.borrow().as_ref() {
            state
                .options
                .replace(Some(options::Options::create(window.0, controls)?));
        }
        state.floating_menu();
        traffic_monitor_rs::native_ui_font::apply(window.0)?;
        if cfg!(test) && !std::env::args_os().any(|argument| argument == "--login-startup") {
            let _ = ShowWindow(window.0, SW_SHOWNORMAL);
        }
    }
    if !cfg!(test) {
        let access = state.recovery_access();
        let visible = !std::env::args_os().any(|argument| argument == "--login-startup")
            || (!state.tray.get().present()
                && !access.taskbar_operable
                && !access.floating_operable);
        state.modern_ui.replace(Some(modern_ui::ModernUi::start(
            state.modern_snapshot(),
            window.0.0 as isize,
            visible,
        )?));
        // SAFETY: from here the WinUI window is the ordinary settings entry point.
        unsafe {
            let _ = ShowWindow(window.0, SW_HIDE);
        }
    }
    state.record_event(Event {
        level: Level::Info,
        module: "desktop",
        operation: "ready",
        result: "ok",
        windows_error: None,
        details: "native window, settings and timer ready",
    });
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and this thread owns the unfiltered window loop.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0;
        if result == -1 {
            return Err(windows::core::Error::from_thread().into());
        }
        if result == 0 {
            break;
        }
        let details_navigation = state
            .network_details
            .borrow()
            .as_ref()
            .is_some_and(|details| details.navigate(&message));
        let geo_window = state.geo_database_window.borrow().clone();
        let geo_navigation = geo_window
            .as_ref()
            .is_some_and(|window| window.navigate(&message));
        let ranking_window = state.process_ranking.borrow().clone();
        if !details_navigation
            && !geo_navigation
            && !state
                .shortcut_window
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state.language_navigation(&message)
            && !state
                .skin_window
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !ranking_window
                .as_ref()
                .is_some_and(|window| window.translate_dialog(&message))
            && !state
                .login_window
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .notifications
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .host_settings_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .history
                .borrow()
                .as_ref()
                .is_some_and(|history| history.navigate(&message))
            && !state
                .history_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .help
                .borrow()
                .as_ref()
                .is_some_and(|help| help.navigate(&message))
            && !state
                .process_details
                .borrow()
                .as_ref()
                .is_some_and(|window| window.handle_message(&message))
            && !state
                .appearance_window
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .process_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
        {
            // SAFETY: GetMessageW supplied a valid message for this thread.
            unsafe {
                if !IsDialogMessageW(window.0, &raw const message).as_bool() {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
        }
        state.poll_updates();
        state.finish_deferred_import_exit(window.0);
        if let Some(ui) = state.modern_ui.borrow().as_ref() {
            ui.publish(state.modern_snapshot());
        }
    }
    // Join WinUI before releasing the controller HWND and its collection/history owners.
    state.modern_ui.borrow_mut().take();
    if let Err(error) = state.process_monitor.finish_history() {
        state.record_event(Event {
            level: Level::Error,
            module: "process_history",
            operation: "shutdown_save",
            result: "failed",
            windows_error: traffic_monitor_rs::history::windows_error(&error),
            details: &error.to_string(),
        });
    }
    state.record_process_history_events();
    if let Some(error) = state.failure.borrow_mut().take() {
        return Err(error.into());
    }
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_metric_controls(hwnd: HWND, state: &WindowState) -> windows::core::Result<()> {
    // SAFETY: all controls are children owned by the current UI thread; creation copies strings.
    unsafe {
        state.connection_choice.set(create_window(
            WINDOW_EX_STYLE::default(),
            w!("COMBOBOX"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            20,
            60,
            620,
            220,
            Some(hwnd),
            Some(HMENU(usize::from(CONNECTION_CHOICE) as *mut _)),
            None,
            None,
        )?);
        let mut labels = [HWND::default(); 4];
        for (index, label) in labels.iter_mut().enumerate() {
            *label = create_window(
                WINDOW_EX_STYLE::default(),
                if index == 2 { w!("EDIT") } else { w!("STATIC") },
                PCWSTR(wide(localization::text("ui.sampling_2")).as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | if index == 2 {
                        WS_TABSTOP | WINDOW_STYLE((ES_READONLY | ES_AUTOHSCROLL) as u32)
                    } else {
                        WINDOW_STYLE::default()
                    },
                20,
                100 + i32::try_from(index).expect("four labels") * 30,
                620,
                28,
                Some(hwnd),
                Some(HMENU((1201 + index) as *mut _)),
                None,
                None,
            )?;
            metric_label::install(*label)?;
        }
        state.metric_labels.set(labels);
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.tray_icon_settings")).as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            20,
            485,
            220,
            30,
            Some(hwnd),
            Some(HMENU(usize::from(TRAY_SETTINGS) as *mut _)),
            None,
            None,
        )?;
    }
    Ok(())
}

fn restore(hwnd: HWND) {
    // SAFETY: every caller supplies this controller's live HWND on its owner thread.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    if let Some(state) = unsafe { pointer.as_ref() } {
        if state
            .modern_ui
            .borrow()
            .as_ref()
            .is_some_and(modern_ui::ModernUi::show)
        {
            return;
        }
    }
    // SAFETY: callback supplies this thread's live top-level window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn show_popup(hwnd: HWND, popup: HMENU, position: Option<windows::Win32::Foundation::POINT>) {
    let mut point = position.unwrap_or_default();
    // SAFETY: all handles belong to this UI thread. No state borrow crosses the modal menu loop.
    unsafe {
        if position.is_none() && GetCursorPos(&raw mut point).is_err() {
            return;
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(popup, TPM_RIGHTBUTTON, point.x, point.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep the window's small set of message handlers in one dispatch"
)]
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows supplies CREATESTRUCTW for WM_NCCREATE; lpCreateParams is our boxed state.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        // SAFETY: GWLP_USERDATA is reserved here for the stable state pointer.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: before WM_NCCREATE and after WM_NCDESTROY userdata is null; otherwise Box is live.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    if !pointer.is_null() {
        // SAFETY: run owns state until window destruction. Only shared references escape this lookup;
        // interior mutable borrows are not retained across calls that pump window messages.
        let state = unsafe { &*pointer };
        if message == state.taskbar_created {
            state
                .shell_revision
                .set(state.shell_revision.get().wrapping_add(1));
            state.tray.set(TrayRegistration::default());
            state.record_event(Event {
                level: Level::Info,
                module: "desktop",
                operation: "taskbar_created",
                result: "observed",
                windows_error: None,
                details: "shell announced a new taskbar",
            });
            // SetWindowPos can synchronously dispatch this notification while reconciliation
            // still owns the taskbar borrow. The existing 250-ms TASKBAR_TIMER performs layout
            // and tray recovery after that native call returns; do not reconcile recursively.
            return LRESULT(0);
        }
        match message {
            TASKBAR_PROCESS_MESSAGE => {
                state.refresh_process_ranking();
                let anchor = state.taskbar.borrow().as_ref().and_then(|display| {
                    if wp.0 == 2 {
                        display.ranking_area()
                    } else {
                        display.status().ok().map(|_| display.interaction_window())
                    }
                });
                if let (Some(anchor), Some(window)) =
                    (anchor, state.process_ranking.borrow().as_ref())
                {
                    if let Err(error) = window.taskbar_click(anchor) {
                        state.windows_failure("ranking_taskbar_click", &error);
                    }
                }
                return LRESULT(0);
            }
            TASKBAR_OPEN_MESSAGE => {
                state.host_shortcut(hwnd, ShortcutHost::Taskbar);
                return LRESULT(0);
            }
            traffic_monitor_rs::host_shortcuts::FLOATING_SHORTCUT_MESSAGE => {
                state.host_shortcut(hwnd, ShortcutHost::Floating);
                return LRESULT(0);
            }
            TASKBAR_MENU_MESSAGE => {
                if let Some(window) = state.process_ranking.borrow().as_ref() {
                    window.dismiss();
                }
                state.floating_menu();
                let position = if lp.0 == -1 {
                    None
                } else {
                    let packed = lp.0.to_le_bytes();
                    Some(windows::Win32::Foundation::POINT {
                        x: i32::from(i16::from_le_bytes([packed[0], packed[1]])),
                        y: i32::from(i16::from_le_bytes([packed[2], packed[3]])),
                    })
                };
                show_popup(hwnd, state.popup, position);
                return LRESULT(0);
            }
            WM_CREATE => {
                // SAFETY: parent is being created; Win32 copies the strings. Child ID is a small integer.
                let label = unsafe {
                    create_window(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        PCWSTR(wide(localization::text("ui.memory_sampling")).as_ptr()),
                        WS_CHILD | WS_VISIBLE,
                        20,
                        20,
                        620,
                        30,
                        Some(hwnd),
                        Some(HMENU(MEMORY_LABEL as usize as *mut _)),
                        None,
                        None,
                    )
                };
                match label {
                    Ok(label) => {
                        state.memory_label.set(label);
                        if let Err(error) = metric_label::install(label)
                            .and_then(|()| create_metric_controls(hwnd, state))
                        {
                            state.failure("create metric controls", error);
                            return LRESULT(-1);
                        }
                        match SettingsControls::create(
                            hwnd,
                            &state.display_settings.borrow(),
                            &state.settings_status,
                        ) {
                            Ok(controls) => {
                                state.settings_controls.replace(Some(controls));
                            }
                            Err(error) => {
                                state.windows_failure("create display settings", &error);
                                return LRESULT(-1);
                            }
                        }
                        state.refresh_memory(hwnd);
                        return LRESULT(0);
                    }
                    Err(error) => {
                        state.windows_failure("create_memory_label", &error);
                        return LRESULT(-1);
                    }
                }
            }
            WM_TIMER if wp.0 == SAMPLE_TIMER => {
                state.poll_process_import(hwnd);
                for update in state.process_monitor.events() {
                    state.record_event(Event {
                        level: if update.windows_error.is_some() {
                            Level::Error
                        } else {
                            Level::Info
                        },
                        module: "service",
                        operation: update.operation,
                        result: if update.windows_error.is_some() {
                            "failed"
                        } else {
                            "observed"
                        },
                        windows_error: update.windows_error,
                        details: &update.text,
                    });
                }
                state.refresh_memory(hwnd);
                return LRESULT(0);
            }
            WM_TIMER if wp.0 == TASKBAR_TIMER => {
                state.reconcile_taskbar(hwnd);
                if let Some(view) = state.floating.borrow().as_ref() {
                    if let Err(error) = view.reconcile() {
                        state.windows_failure("floating_reconcile", &error);
                    }
                }
                return LRESULT(0);
            }
            WM_TIMER if wp.0 == PROCESS_DATA_TIMER => {
                state.refresh_process_details(false);
                state.refresh_process_ranking();
                return LRESULT(0);
            }
            WM_TIMER if wp.0 == RANKING_TIMER => {
                let floating = state.floating.borrow().as_ref().map(FloatingWindow::hwnd);
                let taskbar = state.taskbar.borrow().as_ref().and_then(|display| {
                    display
                        .status()
                        .ok()
                        .map(|_| (display.interaction_window(), display.ranking_area()))
                });
                if let Some(window) = state.process_ranking.borrow().as_ref() {
                    if let Err(error) = window.observe_anchors(
                        floating,
                        taskbar.map(|(window, _)| window),
                        taskbar.and_then(|(_, area)| area),
                    ) {
                        state.windows_failure("ranking_observe", &error);
                    }
                }
                return LRESULT(0);
            }
            FLOATING_CHANGED => {
                if wp.0 == 1 {
                    state.floating_activation_pending.set(false);
                }
                state.save_floating();
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED | WM_THEMECHANGED => {
                if matches!(message, WM_SETTINGCHANGE | WM_THEMECHANGED) {
                    state.skin_theme_changed();
                }
                state.record_event(Event {
                    level: Level::Info,
                    module: "taskbar",
                    operation: "environment_change",
                    result: "observed",
                    windows_error: None,
                    details: &format!("message={message} wparam={} lparam={}", wp.0, lp.0),
                });
                state.reconcile_taskbar(hwnd);
                if let Some(view) = state.floating.borrow().as_ref() {
                    if let Err(error) = view.environment_changed() {
                        state.windows_failure("floating_environment", &error);
                    }
                }
            }
            WM_QUERYENDSESSION => return LRESULT(1),
            WM_ENDSESSION => {
                if wp.0 != 0 {
                    state.stop_collection(CollectionStopReason::SessionEnding);
                    // SAFETY: committed session termination destroys this UI thread's owner.
                    let _ = unsafe { DestroyWindow(hwnd) };
                }
                return LRESULT(0);
            }
            WM_POWERBROADCAST => {
                // PBT_APMSUSPEND / PBT_APMRESUMESUSPEND / PBT_APMRESUMEAUTOMATIC.
                if matches!(wp.0, 4 | 7 | 18) {
                    state.monitor.reset();
                    state.record_event(Event {
                        level: Level::Info,
                        module: "base_monitor",
                        operation: "power_rebaseline",
                        result: "requested",
                        windows_error: None,
                        details: &format!("power_event={}", wp.0),
                    });
                }
                return LRESULT(1);
            }
            windows::Win32::UI::WindowsAndMessaging::WM_NOTIFY => {
                if state
                    .options
                    .borrow()
                    .as_ref()
                    .is_some_and(|options| options.notify(lp))
                {
                    return LRESULT(0);
                }
            }
            windows::Win32::UI::WindowsAndMessaging::WM_SIZE => {
                if let Some(options) = state.options.borrow().as_ref() {
                    options.resize();
                }
            }
            windows::Win32::UI::WindowsAndMessaging::WM_GETMINMAXINFO if lp.0 != 0 => {
                // SAFETY: Win32 supplies the writable limits for this synchronous message.
                unsafe {
                    let info =
                        &mut *(lp.0 as *mut windows::Win32::UI::WindowsAndMessaging::MINMAXINFO);
                    info.ptMinTrackSize.x = traffic_monitor_rs::native_ui_dpi::pixels(hwnd, 760);
                    info.ptMinTrackSize.y = traffic_monitor_rs::native_ui_dpi::pixels(hwnd, 640);
                }
                return LRESULT(0);
            }
            MODERN_MESSAGE => {
                state.modern_actions(hwnd);
                return LRESULT(0);
            }
            WM_CLOSE => {
                // SAFETY: hiding keeps the window and its tray callback alive; no ownership transfer.
                unsafe {
                    if state.tray.get().present()
                        || state.recovery_access().taskbar_operable
                        || state.recovery_access().floating_operable
                    {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                return LRESULT(0);
            }
            TRAY_MESSAGE => {
                if !state.tray.get().version4() {
                    // Version negotiation can fail after a successful ADD. Legacy callbacks carry
                    // the icon ID in WPARAM and the un-packed event in LPARAM.
                    if wp.0 == TRAY_ID as usize {
                        let event = u32::try_from(lp.0).unwrap_or(0);
                        if event == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP
                            || event == NIN_BALLOONUSERCLICK
                        {
                            restore(hwnd);
                        } else if event == windows::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP {
                            state.floating_menu();
                            show_popup(hwnd, state.popup, None);
                        }
                    }
                    return LRESULT(0);
                }
                let event =
                    u32::try_from(lp.0 & 0xffff).expect("callback event is masked to 16 bits");
                if u32::try_from((lp.0 >> 16) & 0xffff).expect("icon ID is masked to 16 bits")
                    != TRAY_ID
                {
                    return LRESULT(0);
                }
                if event == NIN_SELECT
                    || event == (NIN_SELECT | NINF_KEY)
                    || event == NIN_BALLOONUSERCLICK
                {
                    restore(hwnd);
                } else if event == WM_CONTEXTMENU {
                    state.floating_menu();
                    show_popup(hwnd, state.popup, None);
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                if let Some(command) = state
                    .options
                    .borrow()
                    .as_ref()
                    .and_then(|options| options.opacity_command(wp))
                {
                    state.floating_command(hwnd, command);
                    return LRESULT(0);
                }
                if wp.0 & 0xffff == usize::from(CONNECTION_CHOICE)
                    && (wp.0 >> 16) & 0xffff == CBN_SELCHANGE as usize
                {
                    // SAFETY: retrieving the current index from this live native combo.
                    let index = unsafe {
                        SendMessageW(state.connection_choice.get(), CB_GETCURSEL, None, None)
                    }
                    .0;
                    if let Ok(index) = usize::try_from(index) {
                        if let Some((selection, _)) = state.connection_items.borrow().get(index) {
                            state.monitor.select(*selection);
                            state.process_monitor.handle().select_network(*selection);
                        }
                    }
                    return LRESULT(0);
                }
                if let Some(feature) = modern_ui::dialogs::Feature::command(
                    u16::try_from(wp.0 & 0xffff).expect("masked command"),
                ) {
                    if let Some(ui) = state.modern_ui.borrow().as_ref() {
                        ui.open(feature);
                        return LRESULT(0);
                    }
                }
                match u16::try_from(wp.0 & 0xffff).expect("command ID is masked to 16 bits") {
                    command @ (TRAY_SETTINGS
                    | TRAY_AUTO
                    | TRAY_SHOW
                    | TRAY_ICON_FIRST..=TRAY_ICON_LAST) => state.tray_command(hwnd, command),
                    OPEN_SHORTCUTS => state.open_shortcuts(hwnd),
                    APPLY_FLOATING => state.apply_shortcut(ShortcutHost::Floating),
                    APPLY_TASKBAR => state.apply_shortcut(ShortcutHost::Taskbar),
                    OPEN_TASK_MANAGER => state.task_manager(),
                    OPEN_LANGUAGE => state.open_language(hwnd),
                    CHOOSE_SKIN | APPLY_SKIN | LARGE_SKIN | RESET_SKIN => {
                        state.skin_command(u16::try_from(wp.0 & 0xffff).expect("masked command"));
                    }
                    OPEN_PROCESS_RANKING => state.open_process_ranking(None),
                    APPLY_PROCESS_THEME => {
                        if let Err(error) = state.apply_process_theme() {
                            state.failure("process_theme_apply", &error);
                            return LRESULT(1);
                        }
                        return LRESULT(0);
                    }
                    OPEN_RANKING_OPTIONS => {
                        if state.process_ranking.borrow().is_none() {
                            state.open_process_ranking(None);
                        }
                        if let Some(window) = state.process_ranking.borrow().as_ref() {
                            if let Err(error) = window.show_options() {
                                state.windows_failure("ranking_options", &error);
                            }
                        }
                    }
                    OPEN_LOGIN_SETTINGS => {
                        if let Some(window) = state.login_window.borrow().as_ref() {
                            window.show();
                        }
                    }
                    APPLY_LOGIN_SETTINGS => state.apply_login_settings(),
                    ENABLE_COLLECTION => state.set_collection_preference(true),
                    DISABLE_COLLECTION => state.set_collection_preference(false),
                    APPLY_DISPLAY_SETTINGS => state.apply_display_settings(hwnd),
                    OPEN_APPEARANCE => state.open_appearance(hwnd),
                    APPEARANCE_CHANGED => {
                        state.reconcile_taskbar(hwnd);
                        state.record_event(Event {
                            level: Level::Info,
                            module: "taskbar_appearance",
                            operation: "apply",
                            result: "saved",
                            windows_error: None,
                            details: &AppearanceStore::new(&state.data_root)
                                .path()
                                .display()
                                .to_string(),
                        });
                    }
                    OPEN_COMMAND => restore(hwnd),
                    options::CLOSE => {
                        // SAFETY: closing the options hides this owned root without exiting monitoring.
                        unsafe {
                            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                    SHOW_FLOATING
                    | TOPMOST_FLOATING
                    | LOCK_FLOATING
                    | MOUSE_THROUGH_FLOATING
                    | FULLSCREEN_FLOATING
                    | RECOVER_FLOATING
                    | ALLOW_OUTSIDE_FLOATING
                    | SHOW_TASKBAR => {
                        state.floating_command(
                            hwnd,
                            u16::try_from(wp.0 & 0xffff).expect("masked command"),
                        );
                    }
                    c if (OPACITY_FLOATING..OPACITY_FLOATING + 4).contains(&c) => {
                        state.floating_command(hwnd, c);
                    }
                    OPEN_HELP => {
                        if let Some(help) = state.help.borrow().as_ref() {
                            help.show();
                        }
                    }
                    OPEN_GEO_DATABASE => {
                        let geo_window = state.geo_database_window.borrow().clone();
                        if let Some(window) = geo_window {
                            window.show();
                        }
                    }
                    OPEN_NETWORK_DETAILS => {
                        if let Some(details) = state.network_details.borrow().as_ref() {
                            details.show();
                            state.record_event(Event {
                                level: Level::Info,
                                module: "network_details",
                                operation: "open",
                                result: "ok",
                                windows_error: None,
                                details: "current base network selection",
                            });
                        }
                    }
                    OPEN_HISTORY => {
                        state.refresh_history();
                        if let Some(history) = state.history.borrow().as_ref() {
                            history.show();
                        }
                    }
                    OPEN_NOTIFICATIONS => {
                        if let Some(window) = state.notifications.borrow().as_ref() {
                            window.show();
                        }
                    }
                    OPEN_HISTORY_IMPORT => {
                        if let Some(window) = state.history_import.borrow().as_ref() {
                            window.show();
                        }
                    }
                    OPEN_PROCESS_IMPORT => {
                        if let Some(window) = state.process_import.borrow().as_ref() {
                            window.show();
                        }
                    }
                    PREVIEW_PROCESS_IMPORT => state.import_process_data(hwnd),
                    CANCEL_PROCESS_IMPORT => {
                        if let Some(window) = state.process_import.borrow().as_ref() {
                            window.cancel_preview();
                        }
                    }
                    OPEN_HOST_SETTINGS_IMPORT => {
                        if let Some(window) = state.host_settings_import.borrow().as_ref() {
                            window.show();
                        }
                    }
                    PREVIEW_HOST_SETTINGS_IMPORT => state.import_host_settings(hwnd),
                    PREVIEW_HISTORY_IMPORT => {
                        if let Some(window) = state.history_import.borrow().as_ref() {
                            match window.confirmed_snapshot() {
                                Ok(Some(import)) => {
                                    state.monitor.import_history(import);
                                    window.set_result(localization::text(
                                        "ui.importing_durable_results_will_appear_when_complete_background_sampling_continues",
                                    ));
                                }
                                Ok(None) => {
                                    window.set_result(localization::text(
                                        "ui.cancelled_the_import_has_not_been_committed",
                                    ));
                                }
                                Err(error) => {
                                    window.set_result(&localization::format(
                                        "ui.could_not_read_the_source_no_import_was_committed",
                                        &[&error.to_string()],
                                    ));
                                    state.record_event(Event {
                                        level: Level::Error,
                                        module: "host_history",
                                        operation: "import_preview",
                                        result: "failed",
                                        windows_error: error.windows_error,
                                        details: &error.message,
                                    });
                                }
                            }
                        }
                    }
                    DEBUG_CONTROL => state.toggle_debug(hwnd),
                    LOGS_CONTROL => state.open_logs(hwnd),
                    crate::service_panel::OPEN => {
                        if let Err(error) =
                            crate::service_panel::show(hwnd, state.process_monitor.handle())
                        {
                            show_error(&localization::format(
                                "ui.could_not_open_service_settings",
                                &[&error.to_string()],
                            ));
                        }
                    }
                    OPEN_PROCESS_DETAILS => {
                        state.refresh_process_details(false);
                        if let Some(window) = state.process_details.borrow().as_ref() {
                            window.show();
                        }
                    }
                    CRASHES_CONTROL => state.show_crash_details(hwnd),
                    EXIT_COMMAND => {
                        if state.defer_import_exit() {
                            return LRESULT(0);
                        }
                        state.stop_collection(CollectionStopReason::UserExit);
                        state.record_event(Event {
                            level: Level::Info,
                            module: "desktop",
                            operation: "exit_requested",
                            result: "ok",
                            windows_error: None,
                            details: "user command",
                        });
                        // SAFETY: this command destroys only its own top-level window.
                        if let Err(error) = unsafe { DestroyWindow(hwnd) } {
                            state.windows_failure("DestroyWindow", &error);
                        }
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.modern_ui.borrow_mut().take();
                state.stop_collection(CollectionStopReason::UserExit);
                state.save_floating();
                state.floating.borrow_mut().take();
                let taskbar = state.taskbar.borrow_mut().take();
                if let Some(taskbar) = taskbar {
                    let result = taskbar.detach();
                    state.record_event(Event {
                        level: if result.is_ok() {
                            Level::Info
                        } else {
                            Level::Error
                        },
                        module: "taskbar",
                        operation: "detach",
                        result: if result.is_ok() { "ok" } else { "failed" },
                        windows_error: None,
                        details: &format!("{result:?}"),
                    });
                }
                state.remove_tray(hwnd);
                // SAFETY: this window owns the timer; this callback is on the loop's thread.
                unsafe {
                    let _ = KillTimer(Some(hwnd), SAMPLE_TIMER);
                    let _ = KillTimer(Some(hwnd), TASKBAR_TIMER);
                    let _ = KillTimer(Some(hwnd), RANKING_TIMER);
                    let _ = KillTimer(Some(hwnd), PROCESS_DATA_TIMER);
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: clears the pointer before the owner can release state.
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: forwards unhandled messages unchanged to the system default procedure.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

pub fn show_error(message: &str) {
    let message = wide(message);
    // SAFETY: message buffer and title remain valid for the synchronous error dialog.
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(message.as_ptr()), TITLE, MB_OK | MB_ICONERROR);
    }
}
