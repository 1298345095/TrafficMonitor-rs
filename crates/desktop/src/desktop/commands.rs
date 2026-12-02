//! Adapts native command IDs to desktop operations and typed UI features.

use super::{
    CONNECTION_CHOICE, CRASHES_CONTROL, DEBUG_CONTROL, EXIT_COMMAND, LOGS_CONTROL, OPEN_COMMAND,
    OPEN_TASK_MANAGER, TRAY_AUTO, TRAY_ICON_FIRST, TRAY_ICON_LAST, TRAY_SETTINGS, TRAY_SHOW,
    native::{restore, show_error},
    options,
    state::WindowState,
    taskbar_appearance_window::{APPEARANCE_CHANGED, OPEN_APPEARANCE},
    ui_protocol,
};
use crate::{
    geolocation_settings_window::OPEN_GEO_DATABASE,
    help_window::OPEN_HELP,
    history_import_window::{OPEN_HISTORY_IMPORT, PREVIEW_HISTORY_IMPORT},
    history_window::OPEN_HISTORY,
    host_settings_window::{OPEN_HOST_SETTINGS_IMPORT, PREVIEW_HOST_SETTINGS_IMPORT},
    language_window::OPEN_LANGUAGE,
    login_window::{
        APPLY_LOGIN_SETTINGS, DISABLE_COLLECTION, ENABLE_COLLECTION, OPEN_LOGIN_SETTINGS,
    },
    network_details_window::OPEN_NETWORK_DETAILS,
    notification_window::OPEN_NOTIFICATIONS,
    process_details_window::OPEN_PROCESS_DETAILS,
    process_import_window::{CANCEL_PROCESS_IMPORT, OPEN_PROCESS_IMPORT, PREVIEW_PROCESS_IMPORT},
    process_ranking_window::{APPLY_PROCESS_THEME, OPEN_PROCESS_RANKING, OPEN_RANKING_OPTIONS},
    settings_controls::APPLY_DISPLAY_SETTINGS,
    shortcut_window::{APPLY_FLOATING, APPLY_TASKBAR, OPEN_SHORTCUTS},
    skin_window::APPLY_SKIN,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    floating::{
        ALLOW_OUTSIDE_FLOATING, FULLSCREEN_FLOATING, LOCK_FLOATING, MOUSE_THROUGH_FLOATING,
        OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING, SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    host_shortcuts::Host as ShortcutHost,
    localization,
    process_monitor::CollectionStopReason,
    skins::{CHOOSE_SKIN, LARGE_SKIN, RESET_SKIN},
    taskbar_appearance::AppearanceStore,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::{
        CB_GETCURSEL, CBN_SELCHANGE, DestroyWindow, PostMessageW, SendMessageW, WM_CLOSE,
    },
};

const FEATURES: &[(u16, ui_protocol::Feature)] = &[
    (OPEN_NETWORK_DETAILS, ui_protocol::Feature::Network),
    (OPEN_HISTORY, ui_protocol::Feature::History),
    (crate::service_panel::OPEN, ui_protocol::Feature::Service),
    (CHOOSE_SKIN, ui_protocol::Feature::Skin),
    (OPEN_APPEARANCE, ui_protocol::Feature::Appearance),
    (OPEN_LOGIN_SETTINGS, ui_protocol::Feature::Login),
    (OPEN_SHORTCUTS, ui_protocol::Feature::Shortcuts),
    (OPEN_NOTIFICATIONS, ui_protocol::Feature::Notifications),
    (OPEN_PROCESS_RANKING, ui_protocol::Feature::Ranking),
    (OPEN_RANKING_OPTIONS, ui_protocol::Feature::RankingOptions),
    (OPEN_PROCESS_DETAILS, ui_protocol::Feature::Details),
    (OPEN_GEO_DATABASE, ui_protocol::Feature::Geo),
    (OPEN_HISTORY_IMPORT, ui_protocol::Feature::HistoryImport),
    (OPEN_PROCESS_IMPORT, ui_protocol::Feature::ProcessImport),
    (OPEN_HOST_SETTINGS_IMPORT, ui_protocol::Feature::HostImport),
    (OPEN_HELP, ui_protocol::Feature::Help),
    (CRASHES_CONTROL, ui_protocol::Feature::Diagnostics),
];

fn feature_for_command(command: u16) -> Option<ui_protocol::Feature> {
    FEATURES
        .iter()
        .find_map(|&(id, feature)| (id == command).then_some(feature))
}

pub(super) fn desktop_command_id(command: ui_protocol::DesktopCommand) -> Option<u16> {
    use ui_protocol::DesktopCommand;
    Some(match command {
        DesktopCommand::Open(feature) => {
            return FEATURES
                .iter()
                .find_map(|&(id, candidate)| (candidate == feature).then_some(id));
        }
        DesktopCommand::OpenLogs => LOGS_CONTROL,
        DesktopCommand::Collection(true) => ENABLE_COLLECTION,
        DesktopCommand::Collection(false) => DISABLE_COLLECTION,
        DesktopCommand::RecoverFloating => RECOVER_FLOATING,
        DesktopCommand::FloatingOpacity(opacity) => {
            let index = traffic_monitor_rs::floating::OPACITY_CHOICES
                .iter()
                .position(|&value| value == opacity)?;
            OPACITY_FLOATING + u16::try_from(index).expect("four opacity choices")
        }
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "the native menu dispatch table keeps command IDs next to their handlers"
)]
pub(super) fn dispatch_command(state: &WindowState, hwnd: HWND, wp: WPARAM) -> LRESULT {
    if let Some(command) = state
        .windows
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
        let index =
            unsafe { SendMessageW(state.controls.connection.get(), CB_GETCURSEL, None, None) }.0;
        if let Ok(index) = usize::try_from(index)
            && let Some((selection, _)) = state.sampling.connections.borrow().get(index)
        {
            state.sampling.worker.select(*selection);
            state.process.monitor.handle().select_network(*selection);
        }
        return LRESULT(0);
    }
    if let Some(feature) =
        feature_for_command(u16::try_from(wp.0 & 0xffff).expect("masked command"))
        && let Some(ui) = state.modern.ui.borrow().as_ref()
    {
        ui.open(feature);
        return LRESULT(0);
    }
    match u16::try_from(wp.0 & 0xffff).expect("command ID is masked to 16 bits") {
        command @ (TRAY_SETTINGS | TRAY_AUTO | TRAY_SHOW | TRAY_ICON_FIRST..=TRAY_ICON_LAST) => {
            state.tray_command(hwnd, command);
        }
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
            if state.windows.process_ranking.borrow().is_none() {
                state.open_process_ranking(None);
            }
            if let Some(window) = state.windows.process_ranking.borrow().as_ref()
                && let Err(error) = window.show_options()
            {
                state.windows_failure("ranking_options", &error);
            }
        }
        OPEN_LOGIN_SETTINGS => {
            if let Some(window) = state.windows.login.borrow().as_ref() {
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
            state.floating_command(hwnd, u16::try_from(wp.0 & 0xffff).expect("masked command"));
        }
        c if (OPACITY_FLOATING..OPACITY_FLOATING + 4).contains(&c) => {
            state.floating_command(hwnd, c);
        }
        OPEN_HELP => {
            if let Some(help) = state.windows.help.borrow().as_ref() {
                help.show();
            }
        }
        OPEN_GEO_DATABASE => {
            let geo_window = state.windows.geolocation.borrow().clone();
            if let Some(window) = geo_window {
                window.show();
            }
        }
        OPEN_NETWORK_DETAILS => {
            if let Some(details) = state.windows.network_details.borrow().as_ref() {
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
            if let Some(history) = state.windows.history.borrow().as_ref() {
                history.show();
            }
        }
        OPEN_NOTIFICATIONS => {
            if let Some(window) = state.windows.notifications.borrow().as_ref() {
                window.show();
            }
        }
        OPEN_HISTORY_IMPORT => {
            if let Some(window) = state.windows.history_import.borrow().as_ref() {
                window.show();
            }
        }
        OPEN_PROCESS_IMPORT => {
            if let Some(window) = state.windows.process_import.borrow().as_ref() {
                window.show();
            }
        }
        PREVIEW_PROCESS_IMPORT => state.import_process_data(hwnd),
        CANCEL_PROCESS_IMPORT => {
            if let Some(window) = state.windows.process_import.borrow().as_ref() {
                window.cancel_preview();
            }
        }
        OPEN_HOST_SETTINGS_IMPORT => {
            if let Some(window) = state.windows.host_settings_import.borrow().as_ref() {
                window.show();
            }
        }
        PREVIEW_HOST_SETTINGS_IMPORT => state.import_host_settings(hwnd),
        PREVIEW_HISTORY_IMPORT => {
            if let Some(window) = state.windows.history_import.borrow().as_ref() {
                match window.confirmed_snapshot() {
                    Ok(Some(import)) => {
                        state.sampling.worker.import_history(import);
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
            if let Err(error) = crate::service_panel::show(hwnd, state.process.monitor.handle()) {
                show_error(&localization::format(
                    "ui.could_not_open_service_settings",
                    &[&error.to_string()],
                ));
            }
        }
        OPEN_PROCESS_DETAILS => {
            state.refresh_process_details(false);
            if let Some(window) = state.windows.process_details.borrow().as_ref() {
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
    LRESULT(0)
}
