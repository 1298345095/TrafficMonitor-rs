//! Loads retained preferences and constructs the desktop owners before window creation.

use super::{
    menus::{PopupMenu, create_desktop_menu},
    native::show_error,
    state::{
        DesktopPreferences, FloatingState, GeolocationState, ModernSession, NativeControls,
        NativeWindows, ProcessState, SamplingState, TaskbarState, TrayState, WindowState,
    },
};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    fmt::Write as _,
    mem::size_of,
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    display_settings::{DisplaySettings, SettingsStore},
    floating::FloatingSettingsStore,
    host_settings::HostSettingsStore,
    localization::{self, LanguageSession, LanguageStore},
    login::{LoginSettings, LoginStartup},
    monitor::{MemoryReading, MonitorWorker, NetworkSelection},
    process_ranking::{ProcessRanking, ProcessRankingSettings},
    skins::{SkinSettings, SkinSettingsStore, SkinThemeSettings, SkinThemeStore},
    taskbar_appearance::{Appearance, AppearanceStore},
    tray::{TrayRegistration, TraySettings, TrayStore, native::TrayIcons},
    user_data::{RunLog, UserData},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND},
        System::{
            LibraryLoader::GetModuleHandleW,
            SystemInformation::{GetVersionExW, OSVERSIONINFOW},
        },
        UI::WindowsAndMessaging::{HICON, IDC_ARROW, LoadCursorW, RegisterWindowMessageW},
    },
    core::w,
};

pub(super) struct PreparedDesktop {
    pub(super) state: Box<WindowState>,
    // The menu outlives the boxed state and every HWND that borrows its handles.
    _popup: PopupMenu,
    pub(super) instance: HINSTANCE,
    pub(super) icon: HICON,
    pub(super) cursor: windows::Win32::UI::WindowsAndMessaging::HCURSOR,
    pub(super) login_settings: LoginSettings,
    pub(super) login_status: String,
    pub(super) floating_settings: traffic_monitor_rs::floating::FloatingSettings,
    pub(super) skin_initial_error: Option<String>,
    pub(super) geo_update_error: Option<(String, Option<i32>)>,
    pub(super) ranking_preferences_error: Option<std::io::Error>,
}
#[expect(
    clippy::too_many_lines,
    reason = "startup restores preferences and constructs dependent owners in lifetime order"
)]
pub(super) fn prepare(
    data: &UserData,
    run_log: &Rc<RefCell<RunLog>>,
) -> Result<PreparedDesktop, Box<dyn Error>> {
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
    // SAFETY: requesting this process module and system shared cursor requires no ownership transfer.
    let (instance, icon, cursor) = unsafe {
        (
            HINSTANCE(GetModuleHandleW(None)?.0),
            traffic_monitor_rs::application_icon::load()?,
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
        modern: ModernSession {
            ui: RefCell::new(None),
            history_import: RefCell::new(None),
            details_settings: RefCell::new(
                traffic_monitor_rs::process_details::ProcessDetailsSettings::load(data.root()).ok(),
            ),
            process_import: RefCell::new(None),
            exit_after_import: Cell::new(false),
        },
        windows: NativeWindows {
            shortcuts: RefCell::new(None),
            skin: RefCell::new(None),
            process_ranking: RefCell::new(None),
            process_details: RefCell::new(None),
            geolocation: RefCell::new(None),
            login: RefCell::new(None),
            language: RefCell::new(None),
            notifications: RefCell::new(None),
            history_import: RefCell::new(None),
            process_import: RefCell::new(None),
            host_settings_import: RefCell::new(None),
            appearance: RefCell::new(None),
            settings: RefCell::new(None),
            options: RefCell::new(None),
            history: RefCell::new(None),
            help: RefCell::new(None),
            network_details: RefCell::new(None),
        },
        preferences: DesktopPreferences {
            skin_store,
            skin: RefCell::new(skin_settings),
            skin_theme: RefCell::new(skin_theme),
            skin_theme_store,
            floating_store,
            host_settings_store,
            display: RefCell::new(display_settings),
            taskbar_appearance: Rc::new(RefCell::new(taskbar_appearance)),
            display_store: settings_store,
            status: settings_status,
            login: Cell::new(login_settings),
        },
        process: ProcessState {
            monitor:
                traffic_monitor_rs::process_monitor::ProcessMonitorController::start_with_history(
                    data.root().to_path_buf(),
                )?,
            ranking: Rc::new(RefCell::new(ProcessRanking::default())),
            ranking_preferences: Rc::new(RefCell::new(ranking_preferences)),
            ranking_revision: Cell::new(u64::MAX),
            details: Rc::new(RefCell::new(
                traffic_monitor_rs::process_details::ProcessDetailsModel::default(),
            )),
            details_revision: Cell::new(u64::MAX),
            base_selection: Cell::new(NetworkSelection::Automatic),
        },
        geolocation: GeolocationState {
            updates: Rc::new(RefCell::new(geo_updates.ok())),
            last_status: RefCell::new(None),
        },
        floating: FloatingState {
            window: RefCell::new(None),
            activation_pending: Cell::new(floating_activation_pending),
        },
        sampling: SamplingState {
            worker: monitor,
            snapshot: RefCell::new(None),
            publication: Cell::new(None),
            observation: Cell::new(0),
            memory: Cell::new(MemoryReading::Unavailable { error_code: 0 }),
            connections: RefCell::new(Vec::new()),
            history_error: RefCell::new(None),
        },
        controls: NativeControls {
            canvas: RefCell::new(None),
            debug: Cell::new(HWND::default()),
            memory: Cell::new(HWND::default()),
            connection: Cell::new(HWND::default()),
            metrics: Cell::new([HWND::default(); 4]),
        },
        tray: TrayState {
            registration: Cell::new(TrayRegistration::default()),
            settings: Cell::new(tray_settings),
            icons: tray_icons,
            menu: tray_menu,
            error: RefCell::new(None),
        },
        taskbar: TaskbarState {
            display: RefCell::new(None),
            result: RefCell::new(String::new()),
            unavailable_since: Cell::new(None),
        },
        data_root: data.root().to_path_buf(),
        ending: Cell::new(false),
        run_log: Rc::clone(run_log),
        shell_revision: Cell::new(0),
        failure: RefCell::new(None),
        popup: popup.0,
        icon,
        taskbar_created,
    });
    Ok(PreparedDesktop {
        state,
        _popup: popup,
        instance,
        icon,
        cursor,
        login_settings,
        login_status,
        floating_settings,
        skin_initial_error,
        geo_update_error,
        ranking_preferences_error,
    })
}
