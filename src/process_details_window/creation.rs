//! Creates the owner and native children before starting the view timer.
use super::{
    ProcessDetailsWindow, REFRESH_TIMER, State, actions::ActionDialogs, messages::procedure,
    metric_label, resources::DpiContext, wide,
};
use std::{cell::RefCell, mem::size_of, path::PathBuf, rc::Rc};
use traffic_monitor_rs::{
    localization as l10n, process_actions::ActionWorker, process_details::ProcessDetailsModel,
    process_monitor::ProcessMonitorHandle,
};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::{
            Controls::{ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx},
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, IDC_ARROW, LoadCursorW, RegisterClassW,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetTimer, SetWindowPos, WINDOW_EX_STYLE,
                WNDCLASSW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::{PCWSTR, w},
};

pub(super) fn create(
    parent: HWND,
    root: PathBuf,
    model: Rc<RefCell<ProcessDetailsModel>>,
    monitor: ProcessMonitorHandle,
    actions: ActionWorker,
    action_dialogs: Rc<dyn ActionDialogs>,
) -> windows::core::Result<ProcessDetailsWindow> {
    let _dpi_context = DpiContext::enter()?;
    let state = Box::new(State::load(root, model, monitor, actions, action_dialogs));
    let settings = state.settings.borrow().clone();
    let color_mode = state.theme.color_mode.get();
    let geo_settings = state.connections.geo.settings.get();
    let controls = INITCOMMONCONTROLSEX {
        dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>()).expect("common controls size"),
        dwICC: ICC_LISTVIEW_CLASSES,
    };
    // SAFETY: common-control initialization structure is initialized and lives for this call.
    if !unsafe { InitCommonControlsEx(&raw const controls) }.as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        lpszClassName: w!("TrafficMonitorRs.ProcessDetails.v1"),
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
        // SAFETY: shared system cursor is not owned by this window.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        ..Default::default()
    };
    // SAFETY: static class name/callback; reusing the same class after a prior window is safe.
    unsafe {
        RegisterClassW(&raw const class);
    }
    // SAFETY: state is boxed at a stable address and outlives the HWND until Drop destroys it.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_live_process_details")).as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            settings.width,
            settings.height,
            Some(parent),
            None,
            None,
            Some((&raw const *state).cast()),
        )?
    };
    let mut window = ProcessDetailsWindow { hwnd, state };
    if let Some(error) = window.state.controls.create(hwnd, geo_settings.enabled)? {
        window.state.theme.brushes = None;
        window.state.theme.error.replace(Some(error));
    }
    // SAFETY: the top-level window captures PMv2 independently of its unaware owner.
    // Restore saved outer DIPs using its actual monitor DPI exactly once, after HWND creation.
    unsafe {
        let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            settings.width * dpi / 96,
            settings.height * dpi / 96,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
        )?;
    }
    window.state.apply_dpi(hwnd);
    window.layout();
    if let Err(error) = window.apply_color_mode(color_mode) {
        if window.state.theme.error.borrow().is_none() {
            window.state.theme.error.replace(Some(error.to_string()));
        }
        window.state.theme.brushes = None;
        // Apply the readable system palette even if the requested cosmetic update failed.
        let _ = window.apply_color_mode(color_mode);
    }
    // This view owns its theme fonts; its auxiliary status labels share the retained native
    // text renderer used by the standard dialogs without replacing those theme fonts.
    metric_label::install_children(hwnd)?;
    // SAFETY: the live window owns this periodic timer; no callback or borrowed buffer escapes.
    if unsafe { SetTimer(Some(hwnd), REFRESH_TIMER, settings.refresh_ms, None) } == 0 {
        return Err(windows::core::Error::from_thread());
    }
    Ok(window)
}
