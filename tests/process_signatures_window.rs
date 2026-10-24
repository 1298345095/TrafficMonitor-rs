#![allow(
    unsafe_code,
    reason = "production window on a private non-input desktop only"
)]
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture exercises the displayed column and refresh rather than the entire desktop dispatch surface"
)]
mod process_details_window;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_details::ProcessDetailsModel,
    process_monitor::{
        CaptureState, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{
            Controls::{
                LVIF_TEXT, LVITEMW, LVM_GETCOLUMNWIDTH, LVN_GETDISPINFOW, NMHDR, NMLVDISPINFOW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, FindWindowW, GetDlgItem, SendMessageW,
                WINDOW_EX_STYLE, WM_DPICHANGED, WM_NOTIFY, WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

fn text(hwnd: HWND, row: i32, column: i32) -> String {
    let mut buffer = [0_u16; 1024];
    // SAFETY: fixture owns this live parent and list; writable notification storage lives through SendMessage.
    unsafe {
        let mut request = NMLVDISPINFOW {
            hdr: NMHDR {
                hwndFrom: GetDlgItem(Some(hwnd), 2800).unwrap(),
                idFrom: 2800,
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
        SendMessageW(
            hwnd,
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
    reason = "native fixture keeps private desktop ownership and display assertions in one lifetime"
)]
fn private_signature_column_updates_collapsed_group_without_resetting_traffic_and_scales() {
    if std::env::var_os("TM_SIGNATURE_WINDOW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "private_signature_column_updates_collapsed_group_without_resetting_traffic_and_scales", "--nocapture", "--test-threads=1"]).env("TM_SIGNATURE_WINDOW_CHILD", "1").output().unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-signature-window-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let identities: Vec<_> = [40, 41]
        .into_iter()
        .map(|pid| ProcessIdentity {
            pid,
            started_at_100ns: Some(u64::from(pid)),
            name: "same.exe".into(),
        })
        .collect();
    let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32/kernel32.dll");
    let paths = [system, std::env::current_exe().unwrap()];
    let snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: identities
            .iter()
            .map(|identity| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: 13,
                download_bytes: 7,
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
                .zip(paths)
                .map(|(identity, path)| ProcessConnections {
                    identity: identity.clone(),
                    path: Some(path.to_string_lossy().into_owned()),
                    path_error: None,
                    rows: vec![],
                    rows_complete: true,
                })
                .collect(),
        }),
        ..ProcessSnapshot::idle()
    };
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    model.borrow_mut().update(Some(&snapshot));
    // SAFETY: child selects a newly allocated non-input desktop before any windows; never calls SwitchDesktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Signatures.Test.{}", std::process::id())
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
        let data = traffic_monitor_rs::user_data::UserData::open_at(&root).unwrap();
        let log = Rc::new(RefCell::new(
            traffic_monitor_rs::diagnostics::RunLog::start(&data).unwrap(),
        ));
        let log_path = log.borrow().path().to_owned();
        view.set_log(Rc::clone(&log));
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        assert_eq!(text(hwnd, 0, 5), "26");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !text(hwnd, 0, 9).contains("混合") && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            view.refresh();
        }
        assert!(text(hwnd, 0, 9).contains("混合"));
        assert_eq!(text(hwnd, 0, 5), "26");
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 1400,
            bottom: 900,
        };
        SendMessageW(
            hwnd,
            WM_DPICHANGED,
            Some(WPARAM(0x0090 | (0x0090 << 16))),
            Some(LPARAM((&raw mut rect) as isize)),
        );
        assert_eq!(
            SendMessageW(list, LVM_GETCOLUMNWIDTH, Some(WPARAM(9)), None).0,
            480
        );
        let mut failed = snapshot.clone();
        failed.sequence = 2;
        failed.connections.as_mut().unwrap().processes[1].path = Some(
            root.join("missing-fixture.exe")
                .to_string_lossy()
                .into_owned(),
        );
        model.borrow_mut().update(Some(&failed));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !std::fs::read_to_string(&log_path)
            .unwrap()
            .contains("result=unavailable")
            && Instant::now() < deadline
        {
            view.refresh();
            std::thread::sleep(Duration::from_millis(10));
        }
        for _ in 0..5 {
            view.refresh();
        }
        let diagnostic = std::fs::read_to_string(&log_path).unwrap();
        assert_eq!(diagnostic.matches("result=unavailable").count(), 1);
        assert!(diagnostic.contains("operation=open_file"));
        assert!(diagnostic.contains("windows_error=2"));
        drop(view);
        log.borrow_mut().normal_exit().unwrap();
        DestroyWindow(owner).unwrap();
        drop(controller);
    }
    std::fs::remove_dir_all(root).unwrap();
}
