//! Dispatches Win32 messages without owning application state.

use super::{
    MEMORY_LABEL, MODERN_MESSAGE, PROCESS_DATA_TIMER, RANKING_TIMER, SAMPLE_TIMER, TASKBAR_TIMER,
    TRAY_ID, TRAY_MESSAGE,
    commands::dispatch_command,
    native::{create_metric_controls, restore, show_popup, wide},
    state::WindowState,
};
use crate::settings_controls::SettingsControls;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    floating::{FLOATING_CHANGED, FloatingWindow},
    host_shortcuts::Host as ShortcutHost,
    localization, native_metric_label as metric_label,
    native_ui_dpi::create_window,
    process_monitor::CollectionStopReason,
    taskbar::{
        TASKBAR_LAYOUT_MESSAGE, TASKBAR_MENU_MESSAGE, TASKBAR_OPEN_MESSAGE, TASKBAR_PROCESS_MESSAGE,
    },
    tray::TrayRegistration,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY},
            WindowsAndMessaging::{
                CREATESTRUCTW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
                HMENU, KillTimer, PostQuitMessage, SW_HIDE, SetWindowLongPtrW, ShowWindow,
                WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY,
                WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_NCCREATE, WM_NCDESTROY,
                WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_THEMECHANGED, WM_TIMER,
                WS_CHILD, WS_VISIBLE,
            },
        },
    },
    core::{PCWSTR, w},
};

#[allow(
    clippy::too_many_lines,
    reason = "keep the window's small set of message handlers in one dispatch"
)]
pub(super) unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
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
            state.tray.registration.set(TrayRegistration::default());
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
            TASKBAR_LAYOUT_MESSAGE => {
                let current = state
                    .taskbar
                    .display
                    .borrow()
                    .as_ref()
                    .is_some_and(|display| display.interaction_window().0 as usize == wp.0);
                if current {
                    state.reconcile_taskbar(hwnd);
                }
                return LRESULT(0);
            }
            TASKBAR_PROCESS_MESSAGE => {
                state.refresh_process_ranking();
                let anchor = state.taskbar.display.borrow().as_ref().and_then(|display| {
                    if wp.0 == 2 {
                        display.ranking_area()
                    } else {
                        display.status().ok().map(|_| display.interaction_window())
                    }
                });
                if let (Some(anchor), Some(window)) =
                    (anchor, state.windows.process_ranking.borrow().as_ref())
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
                if let Some(window) = state.windows.process_ranking.borrow().as_ref() {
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
                        state.controls.memory.set(label);
                        if let Err(error) = metric_label::install(label)
                            .and_then(|()| create_metric_controls(hwnd, state))
                        {
                            state.failure("create metric controls", error);
                            return LRESULT(-1);
                        }
                        match SettingsControls::create(
                            hwnd,
                            &state.preferences.display.borrow(),
                            &state.preferences.status,
                        ) {
                            Ok(controls) => {
                                state.windows.settings.replace(Some(controls));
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
                for update in state.process.monitor.events() {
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
                if let Some(view) = state.floating.window.borrow().as_ref() {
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
                let floating = state
                    .floating
                    .window
                    .borrow()
                    .as_ref()
                    .map(FloatingWindow::hwnd);
                let taskbar = state.taskbar.display.borrow().as_ref().and_then(|display| {
                    display
                        .status()
                        .ok()
                        .map(|_| (display.interaction_window(), display.ranking_area()))
                });
                if let Some(window) = state.windows.process_ranking.borrow().as_ref() {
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
                    state.floating.activation_pending.set(false);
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
                if let Some(view) = state.floating.window.borrow().as_ref() {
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
                    state.sampling.worker.reset();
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
                    .windows
                    .options
                    .borrow()
                    .as_ref()
                    .is_some_and(|options| options.notify(lp))
                {
                    return LRESULT(0);
                }
            }
            windows::Win32::UI::WindowsAndMessaging::WM_SIZE => {
                if let Some(options) = state.windows.options.borrow().as_ref() {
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
                    if state.tray.registration.get().present()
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
                if !state.tray.registration.get().version4() {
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
            WM_COMMAND => return dispatch_command(state, hwnd, wp),
            WM_DESTROY => {
                state.modern.ui.borrow_mut().take();
                state.stop_collection(CollectionStopReason::UserExit);
                state.save_floating();
                state.floating.window.borrow_mut().take();
                let taskbar = state.taskbar.display.borrow_mut().take();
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
