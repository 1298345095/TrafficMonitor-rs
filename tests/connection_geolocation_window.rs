#![allow(
    unsafe_code,
    reason = "real controls on a private non-input desktop only"
)]
#[path = "support/geolocation.rs"]
mod fixture;
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture exercises the connection pane rather than every window command"
)]
mod process_details_window;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    geolocation::{GeoPaths, GeoSettings},
    process_details::ProcessDetailsModel,
    process_monitor::{
        CaptureState, ConnectionRow, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessMonitorController, ProcessSnapshot, ProcessTraffic, Protocol,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{
            Controls::{
                EM_GETFIRSTVISIBLELINE, EM_GETSEL, EM_LINESCROLL, EM_SETSEL, LVIF_TEXT,
                LVIS_SELECTED, LVITEMW, LVM_GETCOLUMNWIDTH, LVM_SETITEMSTATE, LVN_GETDISPINFOW,
                NM_DBLCLK, NMHDR, NMITEMACTIVATE, NMLVDISPINFOW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, PWSTR, w},
};

fn cell(hwnd: HWND, row: i32, column: i32) -> String {
    list_cell(hwnd, 2806, row, column)
}
fn list_cell(hwnd: HWND, id: usize, row: i32, column: i32) -> String {
    let mut buffer = [0_u16; 512];
    // SAFETY: the private view/list are live; notification and text buffers outlive synchronous dispatch.
    unsafe {
        let mut request = NMLVDISPINFOW {
            hdr: NMHDR {
                hwndFrom: GetDlgItem(Some(hwnd), i32::try_from(id).unwrap()).unwrap(),
                idFrom: id,
                code: LVN_GETDISPINFOW,
            },
            item: LVITEMW {
                mask: LVIF_TEXT,
                iItem: row,
                iSubItem: column,
                pszText: PWSTR(buffer.as_mut_ptr()),
                cchTextMax: 512,
                ..Default::default()
            },
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(id)),
            Some(LPARAM((&raw mut request) as isize)),
        );
    }
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|value| *value == 0).unwrap()])
}
fn choose_connection(hwnd: HWND, index: usize) {
    // SAFETY: synchronous selection messages address only the fixture's private live list.
    unsafe {
        let list = GetDlgItem(Some(hwnd), 2806).unwrap();
        let mut item = LVITEMW {
            stateMask: LVIS_SELECTED,
            ..Default::default()
        };
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM((&raw mut item) as isize)),
        );
        item.state = LVIS_SELECTED;
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(index)),
            Some(LPARAM((&raw mut item) as isize)),
        );
    }
}
fn control_text(control: HWND) -> String {
    // SAFETY: the private live control supplies its length and copies into bounded owned storage.
    unsafe {
        let length = usize::try_from(GetWindowTextLengthW(control)).unwrap();
        let mut buffer = vec![0; length + 1];
        let copied = usize::try_from(GetWindowTextW(control, &mut buffer)).unwrap();
        String::from_utf16_lossy(&buffer[..copied])
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep private desktop, window and controlled endpoint lifetimes together"
)]
fn private_connection_pane_displays_full_geolocation_and_persists_the_off_switch() {
    if std::env::var_os("TM_GEO_WINDOW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "private_connection_pane_displays_full_geolocation_and_persists_the_off_switch",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_GEO_WINDOW_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!("tm-geolocation-window-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    let isp = format!("{}末尾完整标记", "非常长的测试运营商字段".repeat(130));
    std::fs::write(
        paths.ipv4,
        fixture::single_v4(&format!("Australia|Queensland|Brisbane|{isp}|AU")),
    )
    .unwrap();
    std::fs::write(
        paths.ipv6,
        fixture::single_v6("Japan|Tokyo|Tokyo|Fixture IPv6 ISP|JP"),
    )
    .unwrap();
    let identity = ProcessIdentity {
        pid: 66,
        started_at_100ns: Some(100),
        name: "fixture.exe".into(),
    };
    let mut snapshot = ProcessSnapshot {
        session_id: 1,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: identity.clone(),
            upload_bytes: 13,
            download_bytes: 7,
        }],
        connections: Some(ConnectionSnapshot {
            session_id: 1,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            truncated: false,
            errors: vec![],
            processes: vec![ProcessConnections {
                identity: identity.clone(),
                path: Some("C:/fixture.exe".into()),
                path_error: None,
                rows_complete: true,
                rows: vec![
                    ConnectionRow {
                        protocol: Protocol::Tcp,
                        local: "127.0.0.1:1000".parse().unwrap(),
                        remote: Some("1.0.0.1:443".parse().unwrap()),
                        tcp_state: Some(5),
                    },
                    ConnectionRow {
                        protocol: Protocol::Tcp,
                        local: "[::1]:1001".parse().unwrap(),
                        remote: Some("[2400::1]:443".parse().unwrap()),
                        tcp_state: Some(5),
                    },
                ],
            }],
        }),
        ..ProcessSnapshot::idle()
    };
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    model.borrow_mut().update(Some(&snapshot));
    // SAFETY: this fresh child selects its own non-input desktop before creating any window. No SwitchDesktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Geolocation.Test.{}", std::process::id())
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
        // Disabled controller may read SCM status; it requests no collection or service changes.
        let controller = ProcessMonitorController::start();
        let view = process_details_window::ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
        )
        .unwrap();
        let data = traffic_monitor_rs::user_data::UserData::open_at(&root).unwrap();
        let log = Rc::new(RefCell::new(
            traffic_monitor_rs::diagnostics::RunLog::start(&data).unwrap(),
        ));
        let log_path = log.borrow().path().to_owned();
        view.set_log(Rc::clone(&log));
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let mut open = NMITEMACTIVATE {
            hdr: NMHDR {
                hwndFrom: GetDlgItem(Some(hwnd), 2800).unwrap(),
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
            Some(LPARAM((&raw mut open) as isize)),
        );
        let complete = GetDlgItem(Some(hwnd), 2805).expect("full offline location control");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !cell(hwnd, 0, 4).contains("澳大利亚") && Instant::now() < deadline {
            view.refresh();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(cell(hwnd, 0, 4).contains("澳大利亚"));
        assert_eq!(cell(hwnd, 0, 3), "ESTABLISHED");
        let full = control_text(complete);
        assert!(full.contains("C:/fixture.exe"));
        assert!(
            full.contains(&isp),
            "the multiline control retains the entire long field"
        );
        assert!(IsWindowVisible(complete).as_bool());
        assert_ne!(GetWindowLongW(complete, GWL_STYLE) & ES_READONLY, 0);
        assert_ne!(GetWindowLongW(complete, GWL_STYLE) & ES_MULTILINE, 0);
        assert_eq!(list_cell(hwnd, 2800, 0, 5), "13");
        assert_eq!(list_cell(hwnd, 2800, 0, 8), "2");
        SendMessageW(complete, EM_SETSEL, Some(WPARAM(30)), Some(LPARAM(50)));
        SendMessageW(complete, EM_LINESCROLL, None, Some(LPARAM(5)));
        let selection = SendMessageW(complete, EM_GETSEL, None, None);
        let scroll = SendMessageW(complete, EM_GETFIRSTVISIBLELINE, None, None);
        assert!(
            scroll.0 > 0,
            "long text has a real scrollable reading surface"
        );
        for _ in 0..5 {
            view.refresh();
        }
        assert_eq!(SendMessageW(complete, EM_GETSEL, None, None), selection);
        assert_eq!(
            SendMessageW(complete, EM_GETFIRSTVISIBLELINE, None, None),
            scroll
        );
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96);
        assert_eq!(
            SendMessageW(
                GetDlgItem(Some(hwnd), 2806).unwrap(),
                LVM_GETCOLUMNWIDTH,
                Some(WPARAM(4)),
                None
            )
            .0,
            isize::try_from(280 * dpi / 96).unwrap()
        );
        choose_connection(hwnd, 1);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !control_text(complete).contains("Fixture IPv6 ISP") && Instant::now() < deadline {
            view.refresh();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(control_text(complete).contains("[2400::1]:443"));
        assert!(control_text(complete).contains("日本 Tokyo Tokyo Fixture IPv6 ISP"));
        choose_connection(hwnd, 0);
        assert!(control_text(complete).contains(&isp));
        snapshot.sequence = 2;
        snapshot.processes[0].upload_bytes = 0;
        snapshot.processes[0].download_bytes = 0;
        snapshot.connections.as_mut().unwrap().processes[0].rows[0].remote =
            Some("1.1.0.1:443".parse().unwrap());
        model.borrow_mut().update(Some(&snapshot));
        let deadline = Instant::now() + Duration::from_secs(5);
        while cell(hwnd, 0, 4) != "无匹配" && Instant::now() < deadline {
            view.refresh();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(cell(hwnd, 0, 4), "无匹配");
        assert!(
            !control_text(complete).contains(&isp),
            "the previous endpoint's location cannot remain selected"
        );
        assert_eq!(list_cell(hwnd, 2800, 0, 5), "13");
        assert_eq!(list_cell(hwnd, 2800, 0, 8), "2");
        let toggle = GetDlgItem(Some(hwnd), 2808).unwrap();
        SendMessageW(toggle, BM_SETCHECK, Some(WPARAM(0)), None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2808)), None);
        assert!(!GeoSettings::load(&root).unwrap().enabled);
        assert_eq!(cell(hwnd, 0, 4), "");
        assert!(IsWindowVisible(complete).as_bool());
        assert!(control_text(complete).contains("C:/fixture.exe"));
        assert!(!control_text(complete).contains("归属地："));
        let list = GetDlgItem(Some(hwnd), 2806).unwrap();
        assert_eq!(
            SendMessageW(
                list,
                windows::Win32::UI::Controls::LVM_GETCOLUMNWIDTH,
                Some(WPARAM(4)),
                None
            )
            .0,
            0
        );
        std::fs::remove_file(GeoPaths::in_root(&root).ipv6).unwrap();
        SendMessageW(toggle, BM_SETCHECK, Some(WPARAM(1)), None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2808)), None);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !cell(hwnd, 1, 4).contains("IPv6 数据库不可用") && Instant::now() < deadline {
            view.refresh();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(cell(hwnd, 1, 4).contains("IPv6 数据库不可用"));
        for _ in 0..5 {
            view.refresh();
        }
        let diagnostic = std::fs::read_to_string(&log_path).unwrap();
        assert_eq!(
            diagnostic
                .lines()
                .filter(
                    |line| line.contains("module=connection-geolocation operation=lookup ")
                        && line.contains("result=unavailable ")
                )
                .count(),
            1
        );
        SendMessageW(toggle, BM_SETCHECK, None, None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2808)), None);
        let settings_path = root.join("geolocation-settings.json");
        std::fs::write(&settings_path, b"controlled malformed preferences").unwrap();
        SendMessageW(toggle, BM_SETCHECK, Some(WPARAM(1)), None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2808)), None);
        assert_eq!(SendMessageW(toggle, BM_GETCHECK, None, None).0, 0);
        assert_eq!(
            std::fs::read(&settings_path).unwrap(),
            b"controlled malformed preferences"
        );
        assert!(
            std::fs::read_to_string(&log_path)
                .unwrap()
                .lines()
                .any(|line| line
                    .contains("module=connection-geolocation operation=display_switch ")
                    && line.contains("result=failed "))
        );
        std::fs::write(&settings_path, br#"{"version":1,"enabled":false}"#).unwrap();
        snapshot.sequence = 3;
        snapshot.processes[0].identity.started_at_100ns = Some(200);
        snapshot.connections.as_mut().unwrap().processes[0]
            .identity
            .started_at_100ns = Some(200);
        model.borrow_mut().update(Some(&snapshot));
        view.refresh();
        assert_eq!(cell(hwnd, 0, 4), "");
        assert!(!control_text(complete).contains("1.1.0.1"));
        drop(view);
        let restarted = process_details_window::ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
        )
        .unwrap();
        restarted.show();
        let reopened = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        assert_eq!(
            SendMessageW(
                GetDlgItem(Some(reopened), 2808).unwrap(),
                BM_GETCHECK,
                None,
                None
            )
            .0,
            0
        );
        assert_eq!(
            SendMessageW(
                GetDlgItem(Some(reopened), 2806).unwrap(),
                windows::Win32::UI::Controls::LVM_GETCOLUMNWIDTH,
                Some(WPARAM(4)),
                None
            )
            .0,
            0
        );
        drop(restarted);
        log.borrow_mut().normal_exit().unwrap();
        DestroyWindow(owner).unwrap();
        drop(controller);
    }
    std::fs::remove_dir_all(root).unwrap();
}
