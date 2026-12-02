#![allow(
    unsafe_code,
    reason = "native process table fixture on an isolated invisible desktop"
)]
#[path = "../src/process_details_window.rs"]
mod process_details_window;
use process_details_window::ProcessDetailsWindow;
use std::{
    cell::{Cell, RefCell},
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
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{GetUpdateRect, UpdateWindow, ValidateRect},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{
            Controls::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, PWSTR, w},
};

thread_local! {
    static REFRESH_MESSAGES: Cell<[usize; 6]> = const { Cell::new([0; 6]) };
}

unsafe extern "system" fn count_refresh(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    role: usize,
) -> LRESULT {
    REFRESH_MESSAGES.with(|messages| {
        let mut counts = messages.get();
        if role == 0 {
            counts[0] += usize::from(message == LVM_SETITEMCOUNT);
            counts[1] += usize::from(message == WM_ERASEBKGND);
            counts[2] += usize::from(message == WM_PAINT);
        } else if role == 1 {
            counts[3] += usize::from(message == WM_ERASEBKGND);
            counts[4] += usize::from(message == WM_PAINT);
        } else {
            counts[5] += usize::from(message == WM_SETTEXT);
        }
        messages.set(counts);
    });
    // SAFETY: all callbacks and counters belong to this private UI thread, with no borrowed data.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(count_refresh), id);
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one isolated desktop lifetime captures the selected historical table refresh"
)]
fn unchanged_selected_history_timer_does_not_invalidate_the_window() {
    use traffic_monitor_rs::{
        geolocation::GeoSettings,
        process_history::{HistoryTime, ProcessHistory},
    };
    if std::env::var_os("TM_DETAILS_FLICKER_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "unchanged_selected_history_timer_does_not_invalidate_the_window",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_DETAILS_FLICKER_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-details-flicker-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    GeoSettings { enabled: false }.save(&root).unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    let sample = ProcessSnapshot {
        session_id: 900,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "worker.exe".into(),
            },
            upload_bytes: 120,
            download_bytes: 240,
        }],
        ..ProcessSnapshot::idle()
    };
    history
        .observe(&sample, HistoryTime::now().unwrap())
        .unwrap();
    drop(history);
    let controller = ProcessMonitorController::start_with_history(root.clone()).unwrap();
    // SAFETY: all owned windows live on an invisible, non-input desktop in this child.
    // No collector lease is acquired and no real profile or foreground desktop is used.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Details.Flicker.{}", std::process::id())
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
            w!("private flicker fixture"),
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
            Rc::new(RefCell::new(ProcessDetailsModel::default())),
            controller.handle(),
        )
        .unwrap();
        view.show();
        let hwnd = view.hwnd();
        let range = GetDlgItem(Some(hwnd), 2809).unwrap();
        SendMessageW(range, CB_SETCURSEL, Some(WPARAM(5)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
            Some(LPARAM(range.0 as isize)),
        );
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while SendMessageW(list, LVM_GETITEMCOUNT, None, None).0 != 1 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            view.refresh();
        }
        assert_eq!(text(hwnd, 0, 0), "worker.exe");
        assert_eq!(
            (text(hwnd, 0, 5), text(hwnd, 0, 6)),
            ("120".into(), "240".into())
        );
        let selected_flags = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0);
        let selected = LVITEMW {
            stateMask: selected_flags,
            state: selected_flags,
            ..Default::default()
        };
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(0)),
            Some(LPARAM((&raw const selected) as isize)),
        );
        let controls: Vec<_> = (2800..=2809)
            .map(|id| GetDlgItem(Some(hwnd), id).unwrap())
            .collect();
        SetWindowSubclass(list, Some(count_refresh), 100, 0)
            .ok()
            .unwrap();
        SetWindowSubclass(hwnd, Some(count_refresh), 100, 1)
            .ok()
            .unwrap();
        SetWindowSubclass(controls[1], Some(count_refresh), 100, 2)
            .ok()
            .unwrap();
        for control in controls.iter().copied().chain(Some(hwnd)) {
            assert!(ValidateRect(Some(control), None).as_bool());
            assert!(!GetUpdateRect(control, None, false).as_bool());
        }
        REFRESH_MESSAGES.with(|messages| messages.set([0; 6]));
        for _ in 0..3 {
            // The production periodic-refresh message, with unchanged history and selected row.
            SendMessageW(hwnd, WM_TIMER, Some(WPARAM(2810)), None);
            let _ = UpdateWindow(hwnd);
            for control in &controls {
                let _ = UpdateWindow(*control);
            }
        }
        let invalidated: Vec<_> = controls
            .iter()
            .enumerate()
            .filter(|(_, control)| GetUpdateRect(**control, None, false).as_bool())
            .map(|(index, _)| index + 2800)
            .collect();
        let counts = REFRESH_MESSAGES.with(Cell::get);
        eprintln!(
            "unchanged history timer [list-count, list-erase, list-paint, parent-erase, parent-paint, status-text]={counts:?}"
        );
        eprintln!(
            "unchanged history timer invalidated controls: {invalidated:?}; parent={}",
            GetUpdateRect(hwnd, None, false).as_bool()
        );
        assert!(
            counts == [0; 6]
                && invalidated.is_empty()
                && !GetUpdateRect(hwnd, None, false).as_bool(),
            "unchanged historical rows/status must not rebuild or repaint: {counts:?} / {invalidated:?}"
        );
        assert_eq!(
            SendMessageW(
                list,
                LVM_GETNEXTITEM,
                Some(WPARAM(usize::MAX)),
                Some(LPARAM(isize::try_from(LVNI_SELECTED).unwrap()))
            )
            .0,
            0
        );
        // A real range change must still replace the presentation, including an empty result.
        SendMessageW(range, CB_SETCURSEL, Some(WPARAM(2)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
            Some(LPARAM(range.0 as isize)),
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while controller.handle().history_snapshot().is_none_or(|view| {
            view.range != traffic_monitor_rs::process_history::HistoryRange::Yesterday
        }) && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
            view.refresh();
        }
        view.refresh();
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 0);
        SendMessageW(range, CB_SETCURSEL, Some(WPARAM(5)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
            Some(LPARAM(range.0 as isize)),
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while SendMessageW(list, LVM_GETITEMCOUNT, None, None).0 != 1 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            view.refresh();
        }
        assert_eq!(
            (text(hwnd, 0, 5), text(hwnd, 0, 6)),
            ("120".into(), "240".into())
        );
        // A new history payload with the same range/sort must still reach the owner-data cells.
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        let mut source = Vec::new();
        for value in [0x504e_4d48_u32, 4, 1] {
            source.extend(value.to_le_bytes());
        }
        for value in ["worker.exe", "C:\\fixture\\worker.exe"] {
            let words: Vec<_> = value.encode_utf16().collect();
            source.extend(u32::try_from(words.len()).unwrap().to_le_bytes());
            for word in words {
                source.extend(word.to_le_bytes());
            }
        }
        source.extend(1_u32.to_le_bytes());
        for value in [now, 240, 120] {
            source.extend(value.to_le_bytes());
        }
        source.extend([0; 12]);
        let path = root.join("selected-history.dat");
        fs::write(&path, source).unwrap();
        controller.handle().import_history(
            traffic_monitor_rs::process_import::ProcessHistoryImport::read(
                &path,
                traffic_monitor_rs::process_import::LegacyClock {
                    wall_unix_ms: now,
                    uptime_ms: 0,
                },
            )
            .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while text(hwnd, 0, 5) != "240" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            SendMessageW(hwnd, WM_TIMER, Some(WPARAM(2810)), None);
        }
        assert_eq!(
            (text(hwnd, 0, 5), text(hwnd, 0, 6)),
            ("240".into(), "480".into())
        );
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
        while (controller
            .handle()
            .history_snapshot()
            .is_none_or(|view| view.sort != ProcessSort::Name)
            || text(hwnd, 0, 0) != "worker.exe")
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
            view.refresh();
        }
        assert_eq!(
            controller.handle().history_snapshot().unwrap().sort,
            ProcessSort::Name
        );
        assert_eq!(
            (text(hwnd, 0, 5), text(hwnd, 0, 6)),
            ("240".into(), "480".into())
        );
        drop(view);
        DestroyWindow(owner).unwrap();
    }
    controller.finish_history().unwrap();
    drop(controller);
    fs::remove_dir_all(root).unwrap();
}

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
