#![allow(
    unsafe_code,
    reason = "read actual production label metrics on an owned non-input desktop"
)]
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture measures native layout without desktop navigation or table commands"
)]
mod process_details_window;

use std::{cell::RefCell, rc::Rc};
use traffic_monitor_rs::{
    geolocation::GeoSettings,
    localization::{self, LanguageSession, LanguageSettings, LanguageStore},
    process_details::{ProcessDetailsModel, ProcessDetailsSettings},
    process_monitor::ProcessMonitorController,
};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            DT_CALCRECT, DT_WORDBREAK, DrawTextW, GetDC, HGDIOBJ, ReleaseDC, SelectObject,
        },
        System::StationsAndDesktops::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const WRAPPING_SERVICE_STATUS: &str = "Not installed. Basic monitoring remains available; installation requires administrator authorization.\r\nConfirmed identities with traffic remain for this application run; incomplete identities show only the current interval.\r\nNo collection request is active. Process monitoring starts after the service has been installed and enabled.";
const WIDE_WINDOW_WIDTH_DIP: i32 = 1000;
const NARROW_WINDOW_WIDTH_DIP: i32 = 640;

#[test]
fn english_status_fits_its_actual_wrapping_label_and_reflows_following_controls() {
    if std::env::var_os("TM_DETAILS_STATUS_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "english_status_fits_its_actual_wrapping_label_and_reflows_following_controls",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_DETAILS_STATUS_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-details-status-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = LanguageStore::new(&root);
    store
        .save(&LanguageSettings::for_language("en-US").unwrap())
        .unwrap();
    localization::initialize(LanguageSession::start(&store, "zh-CN").unwrap()).unwrap();
    GeoSettings { enabled: false }.save(&root).unwrap();
    ProcessDetailsSettings {
        width: 720,
        height: 640,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    // SAFETY: this process owns the non-input desktop; only its dedicated GUI thread uses it.
    // Joining that thread releases any native helper windows before CloseDesktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Details.Status.{}", std::process::id())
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
        let desktop_value = desktop.0 as usize;
        let result = std::thread::spawn(move || {
            SetThreadDesktop(HDESK(desktop_value as *mut _)).unwrap();
            let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            assert!(!previous.is_invalid());
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("private status fixture"),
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
            let controller = ProcessMonitorController::start();
            let view = process_details_window::ProcessDetailsWindow::create(
                parent,
                root.clone(),
                Rc::new(RefCell::new(ProcessDetailsModel::default())),
                controller.handle(),
            )
            .unwrap();
            verify_wrapping(view.hwnd());
            drop(view);
            drop(controller);
            DestroyWindow(parent).unwrap();
            assert!(!SetThreadDpiAwarenessContext(previous).is_invalid());
            std::fs::remove_dir_all(root).unwrap();
        })
        .join();
        CloseDesktop(desktop).unwrap();
        result.unwrap();
    }
}

unsafe fn verify_wrapping(hwnd: HWND) {
    // SAFETY: this GUI thread owns the actual Details HWND and all of its controls.
    // No timer dispatch can replace the supported status payload during synchronous measurement.
    unsafe {
        let status = GetDlgItem(Some(hwnd), 2801).unwrap();
        let font = SendMessageW(status, WM_GETFONT, None, None);
        let dpi = i32::try_from(GetDpiForWindow(hwnd)).unwrap();
        assert_eq!(
            GetWindowLongPtrW(status, GWL_STYLE) & 0x1f,
            0,
            "SS_LEFT word wrapping"
        );
        let short_minimum = bounds(status).bottom - bounds(status).top;
        let payload: Vec<_> = WRAPPING_SERVICE_STATUS
            .encode_utf16()
            .chain(Some(0))
            .collect();
        SetWindowTextW(status, PCWSTR(payload.as_ptr())).unwrap();
        let mut wide_layout = None;
        // Service and collection guidance must reflow at the supported minimum window width;
        // a short missing-service caption can fit the minimum height with the system message font.
        for (index, width) in [
            WIDE_WINDOW_WIDTH_DIP,
            NARROW_WINDOW_WIDTH_DIP,
            WIDE_WINDOW_WIDTH_DIP,
        ]
        .into_iter()
        .enumerate()
        {
            // SetWindowPos synchronously invokes the real WM_SIZE handler once. Do not
            // send a second layout that could conceal measurement using the old width.
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                width * dpi / 96,
                640 * dpi / 96,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            )
            .unwrap();
            assert_status_fits(status, dpi, width);
            assert_eq!(SendMessageW(status, WM_GETFONT, None, None), font);
            let status_bounds = bounds(status);
            let buttons =
                [2802, 2803, 2804, 2808].map(|id| bounds(GetDlgItem(Some(hwnd), id).unwrap()));
            let action = bounds(GetDlgItem(Some(hwnd), 2807).unwrap());
            let list = bounds(GetDlgItem(Some(hwnd), 2800).unwrap());
            assert!(
                buttons
                    .iter()
                    .all(|button| status_bounds.bottom < button.top && button.bottom < action.top)
            );
            assert!(action.bottom < list.top && list.bottom > list.top);
            let layout = (
                status_bounds.bottom - status_bounds.top,
                buttons[0].top,
                action.top,
                list.top,
            );
            if index == 0 {
                wide_layout = Some(layout);
            } else if index == 1 {
                assert!(
                    layout.0 > wide_layout.unwrap().0,
                    "narrowing must make room for the same wrapping status"
                );
            } else {
                assert_eq!(
                    Some(layout),
                    wide_layout,
                    "widening must shrink the status and restore following rows"
                );
            }
        }
        SetWindowTextW(status, w!("Ready.")).unwrap();
        SendMessageW(hwnd, WM_SIZE, None, None);
        assert_status_fits(status, dpi, WIDE_WINDOW_WIDTH_DIP);
        assert_eq!(bounds(status).bottom - bounds(status).top, short_minimum);
        assert_eq!(SendMessageW(status, WM_GETFONT, None, None), font);
    }
}

unsafe fn assert_status_fits(status: HWND, dpi: i32, width: i32) {
    // SAFETY: buffers and borrowed native font remain live for synchronous text measurement.
    // Restore the HDC selection and release it before any metric assertion can panic.
    unsafe {
        let mut client = RECT::default();
        GetClientRect(status, &raw mut client).unwrap();
        let mut text = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap() + 1];
        let count = usize::try_from(GetWindowTextW(status, &mut text)).unwrap();
        text.truncate(count);
        let font = HGDIOBJ(SendMessageW(status, WM_GETFONT, None, None).0 as *mut _);
        let dc = GetDC(Some(status));
        assert!(!dc.is_invalid());
        let previous = SelectObject(dc, font);
        let mut measured = RECT {
            right: client.right,
            ..Default::default()
        };
        let height = DrawTextW(dc, &mut text, &raw mut measured, DT_CALCRECT | DT_WORDBREAK);
        SelectObject(dc, previous);
        ReleaseDC(Some(status), dc);
        eprintln!("status {width}DIP/{dpi}DPI: required={measured:?} client={client:?}");
        assert!(
            height > 0 && measured.bottom <= client.bottom && measured.right <= client.right,
            "complete status text must fit its actual STATIC client: required={measured:?}, client={client:?}, text={}",
            String::from_utf16_lossy(&text)
        );
    }
}

unsafe fn bounds(hwnd: HWND) -> RECT {
    // SAFETY: caller supplies one of its live production child handles.
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &raw mut rect).unwrap();
        rect
    }
}
