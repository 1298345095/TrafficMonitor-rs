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
#[allow(
    clippy::too_many_lines,
    reason = "one invisible desktop fixture verifies native controls and restores its caller context before cleanup"
)]
fn top_five_window_keeps_width_closes_and_saves_its_name_preference() {
    std::thread::spawn(|| {
        let root = std::env::temp_dir().join(format!(
            "traffic-monitor-ranking-window-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        // SAFETY: fresh thread has no windows; no SwitchDesktop changes the input desktop.
        unsafe {
            let initial_context = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE,
            );
            let name: Vec<_> = format!(
                "TrafficMonitorRs.Ranking.{}.{}",
                std::process::id(),
                GetCurrentThreadId()
            )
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
            // Production companion tables also create native tooltips. A class-only
            // "last HWND" lookup can select a hidden sibling instead of this tool.
            let list = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                windows::Win32::UI::Controls::WC_LISTVIEWW,
                w!(""),
                WS_CHILD,
                0, 0, 100, 100,
                Some(parent), None, None, None,
            ).unwrap();
            let mut tips = Vec::new();
            let mut after_tip = None;
            while let Ok(tip) = FindWindowExW(None, after_tip, windows::Win32::UI::Controls::TOOLTIPS_CLASS, None) {
                tips.push(tip);
                after_tip = Some(tip);
            }
            assert!(tips.len() >= 2, "the real list-view class creates a sibling tooltip");
            let tooltip_text: Vec<u16> = "tracking tool diagnostic".encode_utf16().chain(Some(0)).collect();
            let mut tracking = None;
            for tip in &tips {
                let mut tool = windows::Win32::UI::Controls::TTTOOLINFOW {
                    cbSize: u32::try_from(std::mem::offset_of!(windows::Win32::UI::Controls::TTTOOLINFOW, lpReserved)).unwrap(),
                    ..Default::default()
                };
                if SendMessageW(*tip, windows::Win32::UI::Controls::TTM_ENUMTOOLSW, Some(WPARAM(0)), Some(LPARAM((&raw mut tool) as isize))).0 != 0 && tool.hwnd == parent && tool.uId == 1 {
                    tracking = Some(*tip);
                    assert_eq!(GetWindow(*tip, GW_OWNER).unwrap(), parent);
                    tool.lpszText = windows::core::PWSTR(tooltip_text.as_ptr().cast_mut());
                    SendMessageW(*tip, windows::Win32::UI::Controls::TTM_UPDATETIPTEXTW, None, Some(LPARAM((&raw const tool) as isize)));
                    SendMessageW(*tip, windows::Win32::UI::Controls::TTM_TRACKPOSITION, None, Some(LPARAM((0x0064 << 16) | 0x0064)));
                    SendMessageW(*tip, windows::Win32::UI::Controls::TTM_TRACKACTIVATE, Some(WPARAM(1)), Some(LPARAM((&raw const tool) as isize)));
                    assert!(IsWindowVisible(*tip).as_bool(), "tracking activation is immediate without an automatic initial-delay wait");
                    assert_ne!(tips.last(), Some(tip), "last class match is the unrelated hidden tooltip");
                    assert!(!IsWindowVisible(*tips.last().unwrap()).as_bool());
                    assert_ne!(GetWindow(*tips.last().unwrap(), GW_OWNER).ok(), Some(parent));
                    println!("native tracking tooltip is visible immediately; last of {} class matches is hidden", tips.len());
                    SendMessageW(*tip, windows::Win32::UI::Controls::TTM_TRACKACTIVATE, Some(WPARAM(0)), Some(LPARAM((&raw const tool) as isize)));
                }
            }
            assert!(tracking.is_some());
            DestroyWindow(list).unwrap();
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
            window.show_anchored(parent).unwrap();
            assert!(
                windows::Win32::UI::HiDpi::AreDpiAwarenessContextsEqual(
                    windows::Win32::UI::HiDpi::GetThreadDpiAwarenessContext(),
                    windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE
                )
                .as_bool()
            );
            assert!(IsWindowVisible(hwnd).as_bool());
            assert_ne!(
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & isize::try_from(WS_EX_NOACTIVATE.0).unwrap(),
                0
            );
            let suggested = RECT {
                left: 100,
                top: 100,
                right: 1075,
                bottom: 1030,
            };
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                Some(WPARAM((0x0090 << 16) | 0x0090)),
                Some(LPARAM((&raw const suggested) as isize)),
            );
            let caller = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
            GetWindowRect(hwnd, &raw mut after).unwrap();
            let mut work = windows::Win32::Graphics::Gdi::MONITORINFO {
                cbSize: u32::try_from(std::mem::size_of::<
                    windows::Win32::Graphics::Gdi::MONITORINFO,
                >())
                .unwrap(),
                ..Default::default()
            };
            windows::Win32::Graphics::Gdi::GetMonitorInfoW(
                windows::Win32::Graphics::Gdi::MonitorFromWindow(
                    hwnd,
                    windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                ),
                &raw mut work,
            )
            .ok()
            .unwrap();
            assert!(
                after.left >= work.rcWork.left
                    && after.right <= work.rcWork.right
                    && after.top >= work.rcWork.top
                    && after.bottom <= work.rcWork.bottom,
                "DPI resize must remain within physical work area: {after:?} / {:?}",
                work.rcWork
            );
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(caller);
            assert_eq!(
                (after.right - after.left, after.bottom - after.top),
                (975, 930)
            );
            preferences.borrow_mut().color_mode =
                traffic_monitor_rs::process_ranking::RankingColorMode::Dark;
            window.refresh(NetworkUnit::Kibibytes, "深色");
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);
            let dc = windows::Win32::Graphics::Gdi::GetDC(Some(hwnd));
            assert_eq!(
                windows::Win32::Graphics::Gdi::GetPixel(dc, 4, 4).0,
                0x0020_2020
            );
            windows::Win32::Graphics::Gdi::ReleaseDC(Some(hwnd), dc);
            preferences.borrow_mut().color_mode =
                traffic_monitor_rs::process_ranking::RankingColorMode::Light;
            window.refresh(NetworkUnit::Kibibytes, "浅色");
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);
            let dc = windows::Win32::Graphics::Gdi::GetDC(Some(hwnd));
            assert_eq!(
                windows::Win32::Graphics::Gdi::GetPixel(dc, 4, 4).0,
                0x00f9_f9f9
            );
            windows::Win32::Graphics::Gdi::ReleaseDC(Some(hwnd), dc);
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                Some(WPARAM((0x0060 << 16) | 0x0060)),
                Some(LPARAM((&raw const suggested) as isize)),
            );
            let caller = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
            GetWindowRect(hwnd, &raw mut after).unwrap();
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(caller);
            assert_eq!(
                (after.right - after.left, after.bottom - after.top),
                (650, 620)
            );
            // Synthetic density exceeds this private desktop's work area: every
            // native footer control must still remain reachable inside the popup.
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                Some(WPARAM((0x0180 << 16) | 0x0180)),
                Some(LPARAM((&raw const suggested) as isize)),
            );
            let caller = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
            GetWindowRect(hwnd, &raw mut after).unwrap();
            assert!(after.left >= work.rcWork.left && after.top >= work.rcWork.top);
            assert!(after.right <= work.rcWork.right && after.bottom <= work.rcWork.bottom);
            for id in [41801, 42400, 41803, 41802] {
                let mut control = RECT::default();
                GetWindowRect(GetDlgItem(Some(hwnd), id).unwrap(), &raw mut control).unwrap();
                assert!(control.left >= after.left && control.top >= after.top);
                assert!(control.right <= after.right && control.bottom <= after.bottom);
            }
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(caller);
            window.show_options().unwrap();
            let options = FindWindowW(w!("TrafficMonitorRs.RankingOptions.v1"), None).unwrap();
            let area = GetDlgItem(Some(options), 3501).unwrap();
            SendMessageW(area, BM_SETCHECK, Some(WPARAM(1)), None);
            SetWindowTextW(GetDlgItem(Some(options), 3502).unwrap(), w!("246")).unwrap();
            SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
            let saved = ProcessRankingSettings::load(&root).unwrap();
            assert!(saved.transparent_area);
            assert_eq!(saved.transparent_width, 246);
            SetWindowTextW(GetDlgItem(Some(options), 3502).unwrap(), w!("501")).unwrap();
            SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
            assert_eq!(ProcessRankingSettings::load(&root).unwrap(), saved);
            let bridge = traffic_monitor_rs::ranking_interactions::HoverCardBridge::default();
            window.set_hover_card(Some(bridge.clone()));
            assert!(!IsWindowVisible(hwnd).as_bool());
            window.show_anchored(parent).unwrap();
            window.refresh(NetworkUnit::Kibibytes, "modern hover");
            assert!(bridge.presentation().visible);
            assert!(!IsWindowVisible(hwnd).as_bool(), "modern presentation must not also show the legacy popup");
            assert!(!IsWindowVisible(tracking.unwrap()).as_bool());
            window.set_pinned(false);
            assert!(!bridge.presentation().pinned);
            window.dismiss();
            assert!(!bridge.presentation().visible);
            window.set_hover_card(None);
            window.show_anchored(parent).unwrap();
            assert!(IsWindowVisible(hwnd).as_bool(), "native fallback must remain available");
            // A missing late control must not leave earlier controls using a deleted font.
            for (owner, first_id, late_id) in [(hwnd, 41801, 41802), (options, 3500, 42402)] {
                let first = GetDlgItem(Some(owner), first_id).unwrap();
                let before = SendMessageW(first, WM_GETFONT, None, None);
                DestroyWindow(GetDlgItem(Some(owner), late_id).unwrap()).unwrap();
                SendMessageW(
                    owner,
                    WM_DPICHANGED,
                    Some(WPARAM((0x00c0 << 16) | 0x00c0)),
                    Some(LPARAM((&raw const suggested) as isize)),
                );
                let after = SendMessageW(first, WM_GETFONT, None, None);
                assert_eq!(before, after, "fallible layout must not publish a new font");
                let mut font = windows::Win32::Graphics::Gdi::LOGFONTW::default();
                assert_ne!(
                    windows::Win32::Graphics::Gdi::GetObjectW(
                        windows::Win32::Graphics::Gdi::HGDIOBJ(after.0 as *mut _),
                        i32::try_from(std::mem::size_of_val(&font)).unwrap(),
                        Some((&raw mut font).cast()),
                    ),
                    0,
                    "live control's retained font must remain valid"
                );
            }
            drop(window);
            assert!(!IsWindow(Some(hwnd)).as_bool());
            DestroyWindow(parent).unwrap();
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(initial_context);
        }
        std::fs::remove_dir_all(root).unwrap();
    })
    .join()
    .unwrap();
}
