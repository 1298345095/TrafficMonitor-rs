#![allow(
    unsafe_code,
    reason = "production details HWND metadata on an isolated non-input desktop"
)]
#[path = "../src/process_details_window.rs"]
mod process_details_window;
use std::{cell::RefCell, rc::Rc};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessDetailsSettings},
    process_monitor::ProcessMonitorController,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::Gdi::{ClientToScreen, GetObjectW, HFONT, LOGFONTW},
        System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::{Controls::LVM_GETCOLUMNWIDTH, HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

#[test]
fn details_created_by_unaware_controller_owns_pmv2_children_and_restores_caller() {
    assert_eq!(process_details_window::OPEN_PROCESS_DETAILS, 41700);
    if std::env::var_os("TM_DETAILS_DPI_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "details_created_by_unaware_controller_owns_pmv2_children_and_restores_caller",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_DETAILS_DPI_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&result.stderr));
        return;
    }
    // The fixture caller stays on its original desktop. A dedicated GUI thread owns the private
    // desktop until it exits; Windows may retain COM/input helper message windows after HWND drop.
    // SAFETY: read only this fixture thread's current desktop, without switching the input desktop.
    let caller_desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()).unwrap() };
    let private_desktop = std::thread::spawn(run_private_dpi_fixture).join().unwrap();
    // SAFETY: the owning GUI thread has ended normally. This exact owned handle is no longer
    // assigned to any fixture GUI thread; CloseDesktop remains a checked teardown assertion.
    unsafe {
        assert_eq!(
            GetThreadDesktop(GetCurrentThreadId()).unwrap(),
            caller_desktop
        );
        CloseDesktop(HDESK(private_desktop as *mut _)).unwrap();
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one GUI thread owns desktop, DPI context and production window lifetime"
)]
fn run_private_dpi_fixture() -> usize {
    let root = std::env::temp_dir().join(format!("tm-details-dpi-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    ProcessDetailsSettings {
        width: 900,
        height: 520,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let controller = ProcessMonitorController::start();
    // SAFETY: fresh child uses a private non-input desktop, never changes OS DPI or input desktop.
    let private_desktop = unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Details.Dpi.{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let desktop = CreateDesktopW(
            PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x01ff,
            None,
        )
        .unwrap();
        SetThreadDesktop(desktop).unwrap();
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        let caller = GetThreadDpiAwarenessContext();
        assert_eq!(
            GetAwarenessFromDpiAwarenessContext(caller),
            DPI_AWARENESS_UNAWARE
        );
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("unaware details owner"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(GetDpiForWindow(parent), 96);
        let view = process_details_window::ProcessDetailsWindow::create(
            parent,
            root.clone(),
            Rc::new(RefCell::new(ProcessDetailsModel::default())),
            controller.handle(),
        )
        .unwrap();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let dpi = GetDpiForWindow(hwnd);
        let actual = GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
        let children = [2800, 2801, 2802, 2803, 2807].map(|id| {
            let child = GetDlgItem(Some(hwnd), id).unwrap();
            assert!(
                AreDpiAwarenessContextsEqual(
                    GetWindowDpiAwarenessContext(child),
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
                )
                .as_bool()
            );
            (
                id,
                GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(child)),
                GetDpiForWindow(child),
            )
        });
        eprintln!(
            "unaware owner DPI=96; details awareness={} DPI={dpi}; children={children:?}; caller restored={}",
            actual.0,
            AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), caller).as_bool()
        );
        assert_eq!(actual, DPI_AWARENESS_PER_MONITOR_AWARE);
        assert!(
            AreDpiAwarenessContextsEqual(
                GetWindowDpiAwarenessContext(hwnd),
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
            )
            .as_bool()
        );
        for (_, awareness, child_dpi) in children {
            assert_eq!(awareness, DPI_AWARENESS_PER_MONITOR_AWARE);
            assert_eq!(child_dpi, dpi);
        }
        assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), caller).as_bool());
        // Independent physical queries only after production creation proved PMv2.
        let query_context =
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let scale = |value| value * i32::try_from(dpi).unwrap() / 96;
        let mut bounds = RECT::default();
        GetWindowRect(hwnd, &raw mut bounds).unwrap();
        assert_eq!(
            (bounds.right - bounds.left, bounds.bottom - bounds.top),
            (scale(900), scale(520))
        );
        eprintln!(
            "restored900x520DIP at {dpi}DPI: physical{}x{}",
            bounds.right - bounds.left,
            bounds.bottom - bounds.top
        );
        let mut minimum = MINMAXINFO::default();
        SendMessageW(
            hwnd,
            WM_GETMINMAXINFO,
            None,
            Some(LPARAM((&raw mut minimum) as isize)),
        );
        assert_eq!(
            (minimum.ptMinTrackSize.x, minimum.ptMinTrackSize.y),
            (scale(640), scale(360))
        );
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            scale(640),
            scale(360),
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
        )
        .unwrap();
        SetThreadDpiAwarenessContext(query_context);
        view.show();
        view.refresh();
        let message = MSG::default();
        let _ = view.handle_message(&message);
        assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), caller).as_bool());
        let query_context =
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        verify_physical_layout(hwnd, i32::try_from(dpi).unwrap());
        SendMessageW(hwnd, WM_EXITSIZEMOVE, None, None);
        let saved = ProcessDetailsSettings::load(&root).unwrap();
        assert_eq!((saved.width, saved.height), (640, 360));
        SetThreadDpiAwarenessContext(query_context);
        drop(view);
        let restored = process_details_window::ProcessDetailsWindow::create(
            parent,
            root.clone(),
            Rc::new(RefCell::new(ProcessDetailsModel::default())),
            controller.handle(),
        )
        .unwrap();
        assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), caller).as_bool());
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let query_context =
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        GetWindowRect(hwnd, &raw mut bounds).unwrap();
        assert_eq!(
            (bounds.right - bounds.left, bounds.bottom - bounds.top),
            (scale(640), scale(360))
        );
        verify_physical_layout(hwnd, i32::try_from(dpi).unwrap());
        SetThreadDpiAwarenessContext(query_context);
        drop(restored);
        DestroyWindow(parent).unwrap();
        SetThreadDpiAwarenessContext(previous);
        desktop.0 as usize
    };
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
    private_desktop
}

unsafe fn verify_physical_layout(hwnd: HWND, dpi: i32) {
    // SAFETY: all queried handles belong to the production view and caller uses physical PMv2 coordinates.
    unsafe {
        let scale = |n| n * dpi / 96;
        let mut client = RECT::default();
        GetClientRect(hwnd, &raw mut client).unwrap();
        let mut origin = POINT::default();
        assert!(ClientToScreen(hwnd, &raw mut origin).as_bool());
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: u32::try_from(std::mem::size_of::<NONCLIENTMETRICSW>()).unwrap(),
            ..Default::default()
        };
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            metrics.cbSize,
            Some((&raw mut metrics).cast()),
            0,
            u32::try_from(dpi).unwrap(),
        )
        .unwrap();
        let mut layout = Vec::new();
        for id in [2800, 2801, 2802, 2803, 2807] {
            let child = GetDlgItem(Some(hwnd), id).unwrap();
            let mut rect = RECT::default();
            GetWindowRect(child, &raw mut rect).unwrap();
            rect.left -= origin.x;
            rect.right -= origin.x;
            rect.top -= origin.y;
            rect.bottom -= origin.y;
            assert!(
                rect.left >= 0
                    && rect.top >= 0
                    && rect.right <= client.right
                    && rect.bottom <= client.bottom,
                "child{id}: {rect:?}, client{client:?}"
            );
            let font = HFONT(SendMessageW(child, WM_GETFONT, None, None).0 as *mut _);
            let mut description = LOGFONTW::default();
            assert_ne!(
                GetObjectW(
                    font.into(),
                    i32::try_from(std::mem::size_of::<LOGFONTW>()).unwrap(),
                    Some((&raw mut description).cast())
                ),
                0
            );
            assert_eq!(description.lfHeight, metrics.lfMessageFont.lfHeight);
            assert_eq!(description.lfWeight, metrics.lfMessageFont.lfWeight);
            assert_eq!(description.lfFaceName, metrics.lfMessageFont.lfFaceName);
            layout.push((id, rect));
        }
        let list = layout[0].1;
        let status = layout[1].1;
        let enable = layout[2].1;
        let disable = layout[3].1;
        let action = layout[4].1;
        assert_eq!(
            (list.left, client.bottom - list.bottom),
            (scale(12), scale(12))
        );
        assert!(list.right - list.left > scale(500) && list.bottom - list.top > scale(150));
        assert_eq!(status.bottom - status.top, scale(52));
        assert!(
            status.bottom < enable.top
                && enable.bottom < action.top
                && disable.bottom < action.top
                && action.bottom < list.top
        );
        assert!(
            action.bottom - action.top >= 2 * scale(14),
            "action result needs room for multiple font lines"
        );
        assert_eq!(
            SendMessageW(
                GetDlgItem(Some(hwnd), 2800).unwrap(),
                LVM_GETCOLUMNWIDTH,
                Some(windows::Win32::Foundation::WPARAM(0)),
                None
            )
            .0,
            isize::try_from(scale(250)).unwrap()
        );
        eprintln!(
            "DPI={dpi}; minimum640x360DIP; client={client:?}; children={layout:?}; font={}px",
            metrics.lfMessageFont.lfHeight.unsigned_abs()
        );
    }
}
