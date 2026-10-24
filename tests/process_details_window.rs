#![allow(
    unsafe_code,
    reason = "native process table fixture on an isolated invisible desktop"
)]
#[path = "../src/process_details_window.rs"]
mod process_details_window;
use process_details_window::ProcessDetailsWindow;
use std::{
    cell::RefCell,
    fs,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessDetailsSettings, ProcessSort},
    process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{Controls::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, PWSTR, w},
};

unsafe fn text(window: HWND, row: i32, column: i32) -> String {
    let mut buffer = [0_u16; 256];
    let mut request = NMLVDISPINFOW {
        hdr: NMHDR {
            hwndFrom: unsafe { GetDlgItem(Some(window), 2800).unwrap() },
            idFrom: 2800,
            code: LVN_GETDISPINFOW,
        },
        item: LVITEMW {
            mask: LVIF_TEXT,
            iItem: row,
            iSubItem: column,
            pszText: PWSTR(buffer.as_mut_ptr()),
            cchTextMax: 256,
            ..Default::default()
        },
    };
    // SAFETY: this models the native owner-data notification with valid writable buffers.
    unsafe {
        SendMessageW(
            window,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut request) as isize)),
        );
    }
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|value| *value == 0).unwrap()])
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep the isolated desktop lifetime and historical query/action assertions together"
)]
fn native_history_range_queries_saved_rows_and_disables_live_process_actions() {
    use traffic_monitor_rs::{
        geolocation::GeoSettings,
        process_history::{HistoryTime, ProcessHistory},
    };
    if std::env::var_os("TM_PROCESS_HISTORY_WINDOW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_history_range_queries_saved_rows_and_disables_live_process_actions",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_PROCESS_HISTORY_WINDOW_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-history-window-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    GeoSettings { enabled: false }.save(&root).unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    let mut sample = ProcessSnapshot {
        session_id: 700,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        ..ProcessSnapshot::idle()
    };
    sample.processes = vec![ProcessTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "saved.exe".into(),
        },
        upload_bytes: 120,
        download_bytes: 360,
    }];
    sample.processes.push(ProcessTraffic {
        identity: ProcessIdentity {
            pid: 43,
            started_at_100ns: Some(200),
            name: "before.exe".into(),
        },
        upload_bytes: 60,
        download_bytes: 180,
    });
    sample
        .processes
        .extend((0..4998).map(|index| ProcessTraffic {
            identity: ProcessIdentity {
                pid: index + 100,
                started_at_100ns: Some(u64::from(index) + 300),
                name: format!("z-history-{index:04}.exe"),
            },
            upload_bytes: 1,
            download_bytes: 1,
        }));
    history
        .observe(&sample, HistoryTime::now().unwrap())
        .unwrap();
    drop(history);
    let controller = ProcessMonitorController::start_with_history(root.clone()).unwrap();
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    // SAFETY: child owns all HWNDs on a private, non-input desktop and never switches input desktops.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.History.Test.{}", std::process::id())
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
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("private history fixture"),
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
        let view =
            ProcessDetailsWindow::create(owner, root.clone(), model, controller.handle()).unwrap();
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let range = GetDlgItem(Some(hwnd), 2809).unwrap();
        assert_eq!(SendMessageW(range, CB_GETCOUNT, None, None).0, 6);
        SendMessageW(range, CB_SETCURSEL, Some(WPARAM(1)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
            Some(LPARAM(range.0 as isize)),
        );
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while SendMessageW(list, LVM_GETITEMCOUNT, None, None).0 != 5000
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(10));
            view.refresh();
        }
        assert_eq!(text(hwnd, 0, 0), "saved.exe");
        assert_eq!(
            (text(hwnd, 0, 5), text(hwnd, 0, 6)),
            ("120".into(), "360".into())
        );
        assert_eq!(text(hwnd, 0, 1), "—");
        let mut sort = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut sort) as isize)),
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while text(hwnd, 0, 0) != "before.exe" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            view.refresh();
        }
        assert_eq!(text(hwnd, 0, 0), "before.exe");
        let started = Instant::now();
        for _ in 0..20 {
            view.refresh();
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "historical rows must be ready for virtual UI dispatch"
        );
        assert_ne!(
            GetWindowLongPtrW(GetDlgItem(Some(hwnd), 2804).unwrap(), GWL_STYLE)
                & isize::try_from(WS_DISABLED.0).unwrap(),
            0
        );
        // A historical row cannot dispatch a Shell action or target a reused live PID.
        let selected = LVITEMW {
            stateMask: LVIS_SELECTED,
            state: LVIS_SELECTED,
            ..Default::default()
        };
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(0)),
            Some(LPARAM((&raw const selected) as isize)),
        );
        SendMessageW(
            hwnd,
            WM_CONTEXTMENU,
            Some(WPARAM(list.0 as usize)),
            Some(LPARAM(-1)),
        );
        SendMessageW(hwnd, WM_CLOSE, None, None);
        view.show();
        assert_eq!(text(hwnd, 0, 0), "before.exe");
        drop(view);
        DestroyWindow(owner).unwrap();
    }
    controller.finish_history().unwrap();
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep private desktop fixture lifetime and UI assertions together"
)]
fn native_virtual_table_sorts_expands_scrolls_and_restores_without_owning_collection() {
    assert_eq!(process_details_window::OPEN_PROCESS_DETAILS, 41700);
    if std::env::var_os("TM_PROCESS_DETAILS_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_virtual_table_sorts_expands_scrolls_and_restores_without_owning_collection",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_PROCESS_DETAILS_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-process-details-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let controller = ProcessMonitorController::start();
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    let mut sample = ProcessSnapshot {
        session_id: 123,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        ..ProcessSnapshot::idle()
    };
    sample.processes = (0..5000)
        .map(|index| ProcessTraffic {
            identity: ProcessIdentity {
                pid: index + 1,
                started_at_100ns: Some(133_444_736_000_000_000 + u64::from(index)),
                name: format!("fixture-{index:04}.exe"),
            },
            upload_bytes: u64::from(index),
            download_bytes: u64::from(index) * 2,
        })
        .collect();
    sample.processes[1].identity.name = "fixture-0000.exe".into();
    model.borrow_mut().update(Some(&sample));
    // SAFETY: child creates windows only on its private desktop; input desktop never changes.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.ProcessDetails.Test.{}", std::process::id())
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
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("private details fixture"),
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
        let view = ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
        )
        .unwrap();
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 4999);
        assert_eq!(text(hwnd, 0, 1), "5000");
        let mut click = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut click) as isize)),
        );
        assert!(text(hwnd, 0, 0).contains("fixture-0000.exe (2)"));
        let mut expand = NMITEMACTIVATE {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: NM_DBLCLK,
            },
            iItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut expand) as isize)),
        );
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 5001);
        assert_eq!(text(hwnd, 0, 5), "1");
        assert_eq!(text(hwnd, 1, 1), "1");
        assert!(!text(hwnd, 1, 2).contains("Some("));
        SendMessageW(list, LVM_ENSUREVISIBLE, Some(WPARAM(4900)), Some(LPARAM(0)));
        let before = SendMessageW(list, LVM_GETTOPINDEX, None, None).0;
        assert!(before > 0);
        let started = Instant::now();
        for _ in 0..20 {
            view.refresh();
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(SendMessageW(list, LVM_GETTOPINDEX, None, None).0, before);
        // Verify the minimum geometry and DPI notification path without changing system DPI.
        let mut minimum = MINMAXINFO::default();
        SendMessageW(
            hwnd,
            WM_GETMINMAXINFO,
            None,
            Some(LPARAM((&raw mut minimum) as isize)),
        );
        assert!(minimum.ptMinTrackSize.x >= 640 && minimum.ptMinTrackSize.y >= 360);
        let bounds = RECT {
            left: 50,
            top: 50,
            right: 690,
            bottom: 410,
        };
        SendMessageW(
            hwnd,
            WM_DPICHANGED,
            Some(WPARAM(0x0060 | (0x0060 << 16))),
            Some(LPARAM((&raw const bounds) as isize)),
        );
        let mut list_bounds = RECT::default();
        GetWindowRect(list, &raw mut list_bounds).unwrap();
        assert!(list_bounds.right - list_bounds.left > 500);
        assert!(list_bounds.bottom - list_bounds.top > 150);
        let mut message = MSG::default();
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            if !view.handle_message(&message) {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
        SendMessageW(hwnd, WM_CLOSE, None, None);
        let saved = ProcessDetailsSettings::load(&root).unwrap();
        assert_eq!(saved.sort, ProcessSort::Name);
        assert_eq!((saved.width, saved.height), (640, 360));
        sample.sequence = 2;
        sample.processes.truncate(1);
        sample.processes[0].upload_bytes = 7;
        model.borrow_mut().update(Some(&sample));
        view.refresh();
        view.show();
        assert_eq!(text(hwnd, 0, 5), "8");
        drop(view);
        let restored = ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
        )
        .unwrap();
        restored.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        assert!(text(hwnd, 0, 0).contains("fixture-0000.exe (2)"));
        drop(restored);
        DestroyWindow(owner).unwrap();
    }
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}
