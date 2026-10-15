#![allow(
    unsafe_code,
    reason = "native view proof on a private invisible desktop"
)]

#[path = "../src/history_window.rs"]
mod history_window;

use history_window::HistoryWindow;
use std::{
    fs,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    history::{HistoryRecorder, LocalDate},
    monitor::{
        BaseMonitor, CounterSample, CpuCounters, HistorySnapshot, InterfaceCounters, MemoryReading,
        NetworkSelection,
    },
};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        System::{
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop,
                SetThreadDesktop,
            },
            Threading::GetCurrentThreadId,
        },
        UI::{
            Controls::{LVITEMW, LVM_GETITEMCOUNT, LVM_GETITEMTEXTW},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, PWSTR, w},
};

fn sample(second: u64, download: u64) -> CounterSample {
    CounterSample {
        elapsed: Duration::from_secs(second),
        interfaces: Ok(vec![InterfaceCounters {
            id: 1,
            name: "fixture".into(),
            connected: true,
            loopback: false,
            download_bytes: download,
            upload_bytes: 0,
        }]),
        automatic_interface: Some(1),
        cpu: Ok(CpuCounters {
            idle: 0,
            kernel: second,
            user: second,
        }),
        memory: MemoryReading::Unavailable { error_code: 0 },
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep isolated desktop lifetime and native view sequence together"
)]
fn closing_and_reopening_the_native_list_keeps_recording_without_duplicate_rows() {
    if std::env::var_os("TM_HISTORY_VIEW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "closing_and_reopening_the_native_list_keeps_recording_without_duplicate_rows",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_HISTORY_VIEW_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!(
        "tm-history-view-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let date = LocalDate::new(2026, 10, 15).unwrap();
    recorder
        .observe(&monitor.observe(sample(0, 1000)), date)
        .unwrap();
    recorder
        .observe(&monitor.observe(sample(1, 1100)), date)
        .unwrap();
    // SAFETY: no windows exist yet on this child thread; the input desktop is never switched.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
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
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("history fixture"),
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
        let window = HistoryWindow::create(parent).unwrap();
        let state = |recorder: &HistoryRecorder| HistorySnapshot {
            rows: recorder.rows(),
            status: "fixture saved".into(),
            error: None,
        };
        window.refresh(&state(&recorder)).unwrap();
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.History.v1"), None).unwrap();
        let list = GetDlgItem(Some(hwnd), 1600).unwrap();
        assert!(IsWindowVisible(hwnd).as_bool());
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 1);
        SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindowVisible(hwnd).as_bool());
        recorder
            .observe(&monitor.observe(sample(2, 1150)), date)
            .unwrap();
        for _ in 0..3 {
            window.refresh(&state(&recorder)).unwrap();
            window.show();
            SendMessageW(hwnd, WM_CLOSE, None, None);
        }
        window.show();
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 1);
        let mut text = [0u16; 32];
        let item = LVITEMW {
            iSubItem: 2,
            pszText: PWSTR(text.as_mut_ptr()),
            cchTextMax: 32,
            ..Default::default()
        };
        let count = SendMessageW(
            list,
            LVM_GETITEMTEXTW,
            Some(WPARAM(0)),
            Some(LPARAM((&raw const item) as isize)),
        )
        .0;
        assert_eq!(
            String::from_utf16_lossy(&text[..usize::try_from(count).unwrap()]),
            "150"
        );
        assert_eq!(recorder.rows()[0].download_bytes, 150);
        let source = root.join("history_traffic.dat");
        fs::write(&source, b"lines: \"1\"\n2026/10/14 3\n").unwrap();
        recorder
            .import_legacy(
                &traffic_monitor_rs::history::LegacyHistoryImport::read(&source).unwrap(),
            )
            .unwrap();
        window.refresh(&state(&recorder)).unwrap();
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 2);
        let mut unknown = [0u16; 64];
        let item = LVITEMW {
            iSubItem: 2,
            pszText: PWSTR(unknown.as_mut_ptr()),
            cchTextMax: 64,
            ..Default::default()
        };
        let count = SendMessageW(
            list,
            LVM_GETITEMTEXTW,
            Some(WPARAM(1)),
            Some(LPARAM((&raw const item) as isize)),
        )
        .0;
        assert!(
            String::from_utf16_lossy(&unknown[..usize::try_from(count).unwrap()]).contains("未知")
        );
        let item = LVITEMW {
            iSubItem: 3,
            pszText: PWSTR(unknown.as_mut_ptr()),
            cchTextMax: 64,
            ..Default::default()
        };
        let count = SendMessageW(
            list,
            LVM_GETITEMTEXTW,
            Some(WPARAM(1)),
            Some(LPARAM((&raw const item) as isize)),
        )
        .0;
        assert_eq!(
            String::from_utf16_lossy(&unknown[..usize::try_from(count).unwrap()]),
            "3072"
        );
        let _ = window.navigate(&MSG {
            message: WM_COMMAND,
            wParam: WPARAM(usize::from(history_window::OPEN_HISTORY)),
            ..Default::default()
        });
        drop(window);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        let _ = CloseDesktop(desktop);
    }
    drop(recorder);
    fs::remove_dir_all(root).unwrap();
}
