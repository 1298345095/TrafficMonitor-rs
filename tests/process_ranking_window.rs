#![allow(unsafe_code, reason = "native fixture runs on an invisible desktop")]
#[allow(
    dead_code,
    reason = "desktop entry points are exercised in the desktop fixture"
)]
#[path = "../src/process_ranking_window.rs"]
mod process_ranking_window;
use std::{cell::RefCell, rc::Rc};
use traffic_monitor_rs::{
    display_settings::NetworkUnit,
    process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
    process_ranking::{ProcessRanking, ProcessRankingSettings},
};
use windows::{
    Win32::{
        Foundation::{LPARAM, RECT, WPARAM},
        System::{
            StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

#[test]
fn top_five_window_keeps_width_closes_and_saves_its_name_preference() {
    std::thread::spawn(|| {
        let root = std::env::temp_dir().join(format!(
            "traffic-monitor-ranking-window-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        // SAFETY: fresh thread has no windows; no SwitchDesktop changes the input desktop.
        unsafe {
            let name: Vec<_> = format!(
                "TrafficMonitorRs.Ranking.{}.{}",
                std::process::id(),
                GetCurrentThreadId()
            )
            .encode_utf16()
            .chain(Some(0))
            .collect();
            let _desktop = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            SetThreadDesktop(_desktop).unwrap();
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("ranking parent"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                700,
                650,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let model = Rc::new(RefCell::new(ProcessRanking::default()));
            let preferences = Rc::new(RefCell::new(ProcessRankingSettings::default()));
            let window = process_ranking_window::ProcessRankingWindow::create(
                parent,
                Rc::clone(&model),
                Rc::clone(&preferences),
                root.clone(),
            )
            .unwrap();
            window.show();
            let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessRanking.v1"), None).unwrap();
            let mut before = RECT::default();
            GetWindowRect(hwnd, &raw mut before).unwrap();
            let mut snapshot = ProcessSnapshot::idle();
            snapshot.session_id = 1;
            snapshot.sequence = 1;
            snapshot.interval_ns = 1_000_000_000;
            snapshot.state = CaptureState::Available;
            for pid in 1..=8 {
                snapshot.processes.push(ProcessTraffic {
                    identity: ProcessIdentity {
                        pid,
                        started_at_100ns: Some(1),
                        name: "同名-very-long-name-".repeat(30),
                    },
                    upload_bytes: u64::from(pid) * 1024,
                    download_bytes: u64::from(9 - pid) * 2048,
                });
            }
            model.borrow_mut().observe(Some(&snapshot));
            window.refresh(NetworkUnit::Kibibytes, "有效快照");
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);
            let mut after = RECT::default();
            GetWindowRect(hwnd, &raw mut after).unwrap();
            assert_eq!(before, after);
            assert!(IsWindowVisible(hwnd).as_bool());
            let names = GetDlgItem(Some(hwnd), 41801).unwrap();
            SendMessageW(names, BM_SETCHECK, Some(WPARAM(0)), None);
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(41801)), None);
            assert!(!preferences.borrow().show_process_name);
            assert!(
                !ProcessRankingSettings::load(&root)
                    .unwrap()
                    .show_process_name
            );
            SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
            assert!(!IsWindowVisible(hwnd).as_bool());
            window.show();
            assert!(IsWindowVisible(hwnd).as_bool());
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(41802)), None);
            assert!(!IsWindowVisible(hwnd).as_bool());
            drop(window);
            assert!(!IsWindow(Some(hwnd)).as_bool());
            DestroyWindow(parent).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    })
    .join()
    .unwrap();
}
