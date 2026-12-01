//! Initializes native fallback views and the modern settings endpoint.

use super::{
    CRASHES_CONTROL, DEBUG_CONTROL, LOGS_CONTROL, PROCESS_DATA_TIMER, RANKING_TIMER, SAMPLE_TIMER,
    TASKBAR_TIMER, modern_ui, native::wide, options, startup::PreparedDesktop, state::WindowState,
};
use crate::{
    geolocation_settings_window::GeoDatabaseWindow, help_window::HelpWindow,
    history_import_window::HistoryImportWindow, history_window::HistoryWindow,
    host_settings_window::HostSettingsWindow, login_window::LoginWindow,
    network_details_window::NetworkDetailsWindow, notification_window::NotificationWindow,
    process_details_window::ProcessDetailsWindow, process_import_window::ProcessImportWindow,
    process_ranking_window::ProcessRankingWindow, shortcut_window::OPEN_SHORTCUTS,
    skin_window::SkinWindow,
};
use std::{error::Error, rc::Rc};
use traffic_monitor_rs::{
    diagnostics::{BUILD_ID, Event, Level},
    floating::FloatingWindow,
    localization,
    monitor::NetworkSelection,
    native_ui_dpi::create_window,
    taskbar::TaskbarDisplay,
    user_data::UserData,
};
use windows::{
    Win32::{
        Foundation::{HWND, WPARAM},
        UI::WindowsAndMessaging::{
            BM_SETCHECK, BS_AUTOCHECKBOX, HMENU, SW_HIDE, SW_SHOWNORMAL, SendMessageW, SetTimer,
            ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};

pub(super) fn initialize(
    state: &WindowState,
    hwnd: HWND,
    prepared: &PreparedDesktop,
    data: &UserData,
) -> Result<(), Box<dyn Error>> {
    let run_log = &state.run_log;
    let instance = prepared.instance;
    let login_settings = prepared.login_settings;
    let login_status = &prepared.login_status;
    let floating_settings = prepared.floating_settings.clone();
    let skin_initial_error = prepared.skin_initial_error.clone();
    let geo_update_error = prepared.geo_update_error.clone();
    let ranking_preferences_error = prepared.ranking_preferences_error.as_ref();
    state
        .process
        .monitor
        .handle()
        .select_network(NetworkSelection::Automatic);
    state
        .process
        .monitor
        .handle()
        .request_collection(login_settings.process_monitoring_enabled);
    state.windows.login.replace(Some(LoginWindow::create(
        hwnd,
        login_settings,
        &login_status,
    )?));
    state
        .floating
        .window
        .replace(Some(FloatingWindow::create_deferred(
            hwnd,
            floating_settings,
            state.display_content(),
        )?));
    state.windows.skin.replace(Some(SkinWindow::create(hwnd)?));
    let initial_skin = state.preferences.skin.borrow().clone();
    let initial_error = skin_initial_error.or_else(|| state.apply_skin(initial_skin, false).err());
    if let Some(error) = initial_error {
        state.failure("skin_restore", &error);
        if let Some(view) = state.windows.skin.borrow().as_ref() {
            view.set_theme(&state.preferences.skin_theme.borrow());
            view.result(&localization::format(
                "ui.continuing_with_the_default_appearance_select_the_skin_folder_again_if_needed",
                &[&error],
            ));
        }
    }
    if let Some(view) = state.floating.window.borrow().as_ref() {
        view.present()?;
    }
    match if state
        .floating
        .window
        .borrow()
        .as_ref()
        .is_some_and(|view| view.settings().taskbar_visible)
    {
        state
            .selected_taskbar_root(None)
            .and_then(|root| TaskbarDisplay::attach_to(hwnd, state.display_content(), root))
    } else {
        Err(localization::text("ui.taskbar_monitoring_was_hidden_by_the_user").into())
    } {
        Ok(taskbar) => {
            state
                .taskbar
                .result
                .replace(format!("attached: {:?}", taskbar.status()?));
            state.taskbar.display.replace(Some(taskbar));
        }
        Err(error) => {
            state
                .taskbar
                .result
                .replace(localization::format("ui.not_attached", &[&error]));
        }
    }
    state.record_event(Event {
        level: if state.taskbar.display.borrow().is_some() {
            Level::Info
        } else {
            Level::Error
        },
        module: "taskbar",
        operation: "attach",
        result: if state.taskbar.display.borrow().is_some() {
            "ok"
        } else {
            "failed"
        },
        windows_error: None,
        details: &state.taskbar.result.borrow(),
    });
    state
        .windows
        .help
        .replace(Some(HelpWindow::create(hwnd, data.root().to_path_buf())?));
    state
        .windows
        .network_details
        .replace(Some(NetworkDetailsWindow::create(hwnd)?));
    state
        .windows
        .process_details
        .replace(Some(Rc::new(ProcessDetailsWindow::create(
            hwnd,
            data.root().to_path_buf(),
            Rc::clone(&state.process.details),
            state.process.monitor.handle(),
        )?)));
    if let Some(details) = state.windows.process_details.borrow().as_ref() {
        details.set_log(Rc::clone(&state.run_log));
        details.set_geo_updates(Rc::clone(&state.geolocation.updates));
    }
    let geo_window = GeoDatabaseWindow::create(
        hwnd,
        data.root().to_path_buf(),
        Rc::clone(&state.geolocation.updates),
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
    state.windows.geolocation.replace(Some(Rc::new(geo_window)));
    state
        .windows
        .history
        .replace(Some(HistoryWindow::create_with_root(
            hwnd,
            data.root().to_path_buf(),
        )?));
    state
        .windows
        .notifications
        .replace(Some(NotificationWindow::create(
            hwnd,
            data.root().to_path_buf(),
        )?));
    state
        .windows
        .history_import
        .replace(Some(HistoryImportWindow::create(hwnd)?));
    state
        .windows
        .process_import
        .replace(Some(ProcessImportWindow::create(hwnd)?));
    state
        .windows
        .host_settings_import
        .replace(Some(HostSettingsWindow::create(hwnd)?));
    state
        .windows
        .process_ranking
        .replace(Some(Rc::new(ProcessRankingWindow::create(
            hwnd,
            Rc::clone(&state.process.ranking),
            Rc::clone(&state.process.ranking_preferences),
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
    if let Some(import_window) = state.windows.host_settings_import.borrow().as_ref() {
        match state.preferences.host_settings_store.retained() {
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
    state.reconcile_tray(hwnd);
    state.record_event(Event {
        level: if state.tray.error.borrow().is_some() {
            Level::Error
        } else {
            Level::Info
        },
        module: "tray",
        operation: "initial_state",
        result: if state.tray.error.borrow().is_some() {
            "failed"
        } else if state.tray.registration.get().present() {
            "visible"
        } else {
            "hidden"
        },
        windows_error: None,
        details: &format!(
            "requested_show={} actual_icon={:?} recovery_protected={}",
            state.tray.settings.get().show,
            state.tray.registration.get().icon(),
            !state.tray.settings.get().show
                && state
                    .tray
                    .settings
                    .get()
                    .effective_visible(state.recovery_access())
        ),
    });
    // SAFETY: window is live, timer ID is private to this window, and no callback is supplied.
    if unsafe { SetTimer(Some(hwnd), SAMPLE_TIMER, 250, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: a separate UI timer bounds taskbar discovery/recovery retries to 250 ms.
    if unsafe { SetTimer(Some(hwnd), TASKBAR_TIMER, 250, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: same UI owner; the timer observes metadata and never waits for collection.
    if unsafe { SetTimer(Some(hwnd), RANKING_TIMER, 100, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: observes the shared admitted process view independently of base sampling/hover.
    if unsafe { SetTimer(Some(hwnd), PROCESS_DATA_TIMER, 100, None) } == 0 {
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
            &if state.taskbar.display.borrow().is_some() {
                localization::text("ui.attached").to_owned()
            } else {
                state.taskbar.result.borrow().clone()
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
            Some(hwnd),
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
            Some(hwnd),
            Some(HMENU(usize::from(DEBUG_CONTROL) as *mut _)),
            Some(instance),
            None,
        )?;
        state.controls.debug.set(checkbox);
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
            Some(hwnd),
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
            Some(hwnd),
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
            Some(hwnd),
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
            Some(hwnd),
            Some(HMENU(1005_usize as *mut _)),
            Some(instance),
            None,
        )?;
        if let Some(controls) = state.windows.settings.borrow().as_ref() {
            state
                .windows
                .options
                .replace(Some(options::Options::create(hwnd, controls)?));
        }
        state.floating_menu();
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        if cfg!(test) && !std::env::args_os().any(|argument| argument == "--login-startup") {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
    }
    if !cfg!(test) {
        let access = state.recovery_access();
        let visible = state.preferences.login.get().show_settings_on_start(
            std::env::args_os().any(|argument| argument == "--login-startup"),
            state.tray.registration.get().present()
                || access.taskbar_operable
                || access.floating_operable,
        );
        let ui = modern_ui::ModernUi::start(state.modern_snapshot(), hwnd.0 as isize, visible)?;
        if let Some(ranking) = state.windows.process_ranking.borrow().as_ref() {
            ranking.set_hover_card(Some(ui.hover_card()));
        }
        state.modern.ui.replace(Some(ui));
        // SAFETY: from here the WinUI window is the ordinary settings entry point.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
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

    Ok(())
}
