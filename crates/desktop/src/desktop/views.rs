//! Initializes native presentations and the sole `WinUI` settings endpoint.
use super::{
    RANKING_TIMER, SAMPLE_TIMER, TASKBAR_TIMER, modern_ui, ranking_hover::RankingHover,
    startup::PreparedDesktop, state::WindowState,
};
use std::error::Error;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    floating::FloatingWindow,
    localization,
    monitor::NetworkSelection,
    taskbar::TaskbarDisplay,
};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::SetTimer};
pub(super) fn initialize(
    state: &WindowState,
    hwnd: HWND,
    prepared: &PreparedDesktop,
) -> Result<(), Box<dyn Error>> {
    let login_settings = prepared.login_settings;
    initialize_native(state, hwnd, prepared)?;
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

    // SAFETY: this thread owns the controller throughout the timer lifetime.
    for (id, interval_ms) in [
        (SAMPLE_TIMER, 250),
        (TASKBAR_TIMER, 250),
        (RANKING_TIMER, 100),
    ] {
        if unsafe { SetTimer(Some(hwnd), id, interval_ms, None) } == 0 {
            return Err(windows_result::Error::from_thread().into());
        }
    }
    if let Some((error, code)) = &prepared.geo_update_error {
        state.record_event(Event {
            level: Level::Warning,
            module: "geolocation-updates",
            operation: "start",
            result: "failed",
            windows_error: *code,
            details: error,
        });
    }
    if let Some(error) = &prepared.ranking_preferences_error {
        state.record_event(Event {
            level: Level::Warning,
            module: "process_ranking",
            operation: "load_settings",
            result: "defaults_used",
            windows_error: error.raw_os_error(),
            details: &error.to_string(),
        });
    }
    if !cfg!(test) {
        let access = state.recovery_access();
        let visible = login_settings.show_settings_on_start(
            std::env::args_os().any(|arg| arg == "--login-startup"),
            state.tray.registration.get().present()
                || access.taskbar_operable
                || access.floating_operable,
        );
        let ui = modern_ui::ModernUi::start(state.modern_snapshot(), hwnd.0 as isize, visible)?;
        state.process.hover.replace(Some(RankingHover::new(
            ui.hover_card(),
            std::rc::Rc::clone(&state.process.ranking_preferences),
        )));
        state.modern.ui.replace(Some(ui));
    }
    state.record_event(Event {
        level: Level::Info,
        module: "desktop",
        operation: "ready",
        result: "ok",
        windows_error: None,
        details: &state.preferences.status,
    });
    Ok(())
}

fn initialize_native(
    state: &WindowState,
    hwnd: HWND,
    prepared: &PreparedDesktop,
) -> Result<(), Box<dyn Error>> {
    let floating_settings = prepared.floating_settings.clone();
    state
        .process
        .monitor
        .handle()
        .select_network(NetworkSelection::Automatic);
    state
        .process
        .monitor
        .handle()
        .request_collection(prepared.login_settings.process_monitoring_enabled);
    state
        .floating
        .window
        .replace(Some(FloatingWindow::create_deferred(
            hwnd,
            floating_settings,
            state.display_content(),
        )?));

    let initial_skin = state.preferences.skin.borrow().clone();
    if let Some(error) = prepared
        .skin_initial_error
        .clone()
        .or_else(|| state.apply_skin(initial_skin, false).err())
    {
        state.failure("skin_restore", &error);
    }
    if let Some(view) = state.floating.window.borrow().as_ref() {
        view.present()?;
    }
    let selected_root = state.selected_taskbar_root(None);
    match if state
        .floating
        .window
        .borrow()
        .as_ref()
        .is_some_and(|view| view.settings().taskbar_visible)
    {
        selected_root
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
    Ok(())
}
