#![allow(
    unsafe_code,
    reason = "production window fixture confined to a private non-input desktop"
)]
#[path = "../src/process_details_window.rs"]
mod process_details_window;
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessSort},
    process_monitor::{
        CaptureState, ConnectionRow, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessMonitorController, ProcessSnapshot, ProcessTraffic, Protocol,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{Controls::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, PWSTR, w},
};

unsafe fn text(hwnd: HWND, list: i32, row: i32, column: i32) -> String {
    let mut buffer = [0_u16; 1024];
    let mut request = NMLVDISPINFOW {
        hdr: NMHDR {
            // SAFETY: hwnd is the fixture-owned live parent; its child is borrowed on this UI thread.
            hwndFrom: unsafe { GetDlgItem(Some(hwnd), list).unwrap() },
            idFrom: usize::try_from(list).unwrap(),
            code: LVN_GETDISPINFOW,
        },
        item: LVITEMW {
            mask: LVIF_TEXT,
            iItem: row,
            iSubItem: column,
            pszText: PWSTR(buffer.as_mut_ptr()),
            cchTextMax: 1024,
            ..Default::default()
        },
    };
    // SAFETY: synchronous native notification points to initialized writable output storage.
    unsafe {
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(usize::try_from(list).unwrap())),
            Some(LPARAM((&raw mut request) as isize)),
        );
    }
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|v| *v == 0).unwrap()])
}
unsafe fn expand(hwnd: HWND, row: i32) {
    let mut notification = NMITEMACTIVATE {
        hdr: NMHDR {
            // SAFETY: the fixture keeps the parent and member list alive through this synchronous notification.
            hwndFrom: unsafe { GetDlgItem(Some(hwnd), 2800).unwrap() },
            idFrom: 2800,
            code: NM_DBLCLK,
        },
        iItem: row,
        ..Default::default()
    };
    // SAFETY: initialized activation notification lives through synchronous delivery.
    unsafe {
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut notification) as isize)),
        );
    }
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep isolated desktop ownership and observable native assertions in one fixture lifetime"
)]
fn native_member_expansion_switches_live_connections_and_keeps_unavailable_feedback() {
    assert_eq!(process_details_window::OPEN_PROCESS_DETAILS, 41700);
    if std::env::var_os("TM_CONNECTIONS_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_member_expansion_switches_live_connections_and_keeps_unavailable_feedback",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_CONNECTIONS_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!("tm-connections-window-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let geo_settings = traffic_monitor_rs::geolocation::update::GeoUpdateSettings {
        enabled: false,
        update_days: 23,
        proxy: "http://127.0.0.1:1080".into(),
    };
    geo_settings.save(&root).unwrap();
    let geo_updates = Rc::new(RefCell::new(Some(
        traffic_monitor_rs::geolocation::update::GeoUpdateManager::with_sources(
            root.clone(),
            geo_settings.clone(),
            traffic_monitor_rs::geolocation::update::GeoSources {
                ipv4: vec![],
                ipv6: vec![],
            },
        )
        .unwrap(),
    )));
    traffic_monitor_rs::process_details::ProcessDetailsSettings {
        sort: ProcessSort::Pid,
        descending: false,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let identities: Vec<_> = [40, 41]
        .into_iter()
        .map(|pid| ProcessIdentity {
            pid,
            started_at_100ns: Some(u64::from(pid)),
            name: "browser.exe".into(),
        })
        .collect();
    let mut snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: identities
            .iter()
            .map(|identity| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: 1,
                download_bytes: 0,
            })
            .collect(),
        connections: Some(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            errors: vec![],
            truncated: false,
            processes: identities
                .iter()
                .enumerate()
                .map(|(index, identity)| ProcessConnections {
                    identity: identity.clone(),
                    path: Some(format!("C:\\fixture-{index}.exe")),
                    path_error: None,
                    rows_complete: true,
                    rows: vec![ConnectionRow {
                        protocol: if index == 0 {
                            Protocol::Tcp
                        } else {
                            Protocol::Udp
                        },
                        local: "127.0.0.1:5000".parse().unwrap(),
                        remote: None,
                        tcp_state: (index == 0).then_some(2),
                    }],
                })
                .collect(),
        }),
        ..ProcessSnapshot::idle()
    };
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    model.borrow_mut().update(Some(&snapshot));
    // SAFETY: all windows are created only after selecting a new invisible desktop; input desktop is untouched.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Connections.Test.{}", std::process::id())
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
            w!("private fixture"),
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
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
        )
        .unwrap();
        view.set_geo_updates(Rc::clone(&geo_updates));
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let mut message = MSG::default();
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            if !view.handle_message(&message) {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
        expand(hwnd, 0); // expand same-name members first.
        assert_eq!(
            model
                .borrow()
                .rows(
                    ProcessSort::Name,
                    false,
                    &BTreeSet::from(["browser.exe".into()])
                )
                .len(),
            3
        );
        expand(hwnd, 1);
        let connections = GetDlgItem(Some(hwnd), 2806).expect("connection child table");
        assert!(IsWindowVisible(connections).as_bool());
        assert_eq!(text(hwnd, 2800, 0, 8), "2");
        assert_eq!(text(hwnd, 2806, 0, 0), "TCP");
        assert_eq!(text(hwnd, 2806, 0, 3), "LISTENING");
        expand(hwnd, 2);
        assert_eq!(text(hwnd, 2806, 0, 0), "UDP");
        assert_eq!(text(hwnd, 2806, 0, 3), "-");
        snapshot.sequence = 2;
        snapshot.connections.as_mut().unwrap().processes[1]
            .rows
            .clear();
        model.borrow_mut().update(Some(&snapshot));
        view.refresh();
        assert_eq!(SendMessageW(connections, LVM_GETITEMCOUNT, None, None).0, 0);
        model.borrow_mut().update(None);
        view.refresh();
        let information = GetDlgItem(Some(hwnd), 2805).unwrap();
        let mut buffer = [0_u16; 2048];
        GetWindowTextW(information, &mut buffer);
        assert!(String::from_utf16_lossy(&buffer).contains("不可用"));
        // Check physical minimum layout under the window's context; no OS DPI change.
        let previous = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let mut minimum = MINMAXINFO::default();
        SendMessageW(
            hwnd,
            WM_GETMINMAXINFO,
            None,
            Some(LPARAM((&raw mut minimum) as isize)),
        );
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            minimum.ptMinTrackSize.x,
            minimum.ptMinTrackSize.y,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
        let mut client = windows::Win32::Foundation::RECT::default();
        GetClientRect(hwnd, &raw mut client).unwrap();
        let mut origin = windows::Win32::Foundation::POINT::default();
        windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &raw mut origin)
            .ok()
            .unwrap();
        let mut previous_bottom = origin.y;
        for child in [
            GetDlgItem(Some(hwnd), 2800).unwrap(),
            information,
            connections,
        ] {
            let mut rect = windows::Win32::Foundation::RECT::default();
            GetWindowRect(child, &raw mut rect).unwrap();
            assert!(rect.left >= origin.x && rect.right <= origin.x + client.right);
            assert!(rect.top >= previous_bottom && rect.bottom <= origin.y + client.bottom);
            assert!(
                rect.bottom - rect.top >= 60,
                "minimum connection pane remains scrollable/readable"
            );
            assert_ne!(SendMessageW(child, WM_GETFONT, None, None).0, 0);
            previous_bottom = rect.bottom;
        }
        windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(previous);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2804)), None);
        assert!(!IsWindowVisible(connections).as_bool());
        SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindowVisible(hwnd).as_bool());
        // The desktop can synchronize a hidden detail pane after an install/settings change.
        view.sync_geolocation(true, true);
        let geo_toggle = GetDlgItem(Some(hwnd), 2808).unwrap();
        assert_eq!(SendMessageW(geo_toggle, BM_GETCHECK, None, None).0, 1);
        SendMessageW(geo_toggle, BM_SETCHECK, Some(WPARAM(0)), None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2808)), None);
        let saved_geo =
            traffic_monitor_rs::geolocation::update::GeoUpdateSettings::load(&root).unwrap();
        assert_eq!(saved_geo, geo_settings);
        assert!(!geo_updates.borrow().as_ref().unwrap().settings().enabled);
        drop(view);
        drop(controller);
        DestroyWindow(owner).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}
