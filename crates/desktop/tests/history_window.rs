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
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{
            Controls::{
                LVITEMW, LVM_GETITEMCOUNT, LVM_GETITEMTEXTW, LVN_COLUMNCLICK, MCM_SETCURSEL,
                MCN_SELCHANGE, NMHDR, NMLISTVIEW, NMSELCHANGE,
            },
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
        cpu_frequency_ghz: traffic_monitor_rs::monitor::Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
    }
}

unsafe fn wait_for_cell(
    hwnd: windows::Win32::Foundation::HWND,
    row: usize,
    column: i32,
    expected: &str,
) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let mut message = MSG::default();
        // SAFETY: test pumps only this private desktop's UI thread.
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
            let mut text = [0u16; 128];
            let item = LVITEMW {
                iSubItem: column,
                pszText: PWSTR(text.as_mut_ptr()),
                cchTextMax: 128,
                ..Default::default()
            };
            let count = SendMessageW(
                GetDlgItem(Some(hwnd), 1600).unwrap(),
                LVM_GETITEMTEXTW,
                Some(WPARAM(row)),
                Some(LPARAM((&raw const item) as isize)),
            )
            .0;
            let actual = String::from_utf16_lossy(&text[..usize::try_from(count).unwrap()]);
            if actual == expected {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "expected {expected}, got {actual}"
            );
        }
        std::thread::sleep(Duration::from_millis(10));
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
        let window = HistoryWindow::create_with_root(parent, root.clone()).unwrap();
        let state = |recorder: &HistoryRecorder| HistorySnapshot {
            rows: recorder.rows(),
            status: "fixture saved".into(),
            error: None,
        };
        window.refresh(&state(&recorder)).unwrap();
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.History.v1"), None).unwrap();
        probe_history_dpi_layout(hwnd);
        wait_for_cell(hwnd, 0, 2, "100 B");
        let list = GetDlgItem(Some(hwnd), 1600).unwrap();
        assert!(IsWindowVisible(hwnd).as_bool());
        assert!(
            GetDlgItem(Some(hwnd), 1900).is_ok(),
            "view selector is available"
        );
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
        wait_for_cell(hwnd, 0, 2, "150 B");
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
            "150 B"
        );
        assert_eq!(recorder.rows()[0].download_bytes, 150);
        assert!(window.diagnostics().is_empty());
        let start = GetDlgItem(Some(hwnd), 1903).unwrap();
        let end = GetDlgItem(Some(hwnd), 1904).unwrap();
        SetWindowTextW(start, w!("2026-10-16")).unwrap();
        SetWindowTextW(end, w!("2026-10-15")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40800)), None);
        window.refresh(&state(&recorder)).unwrap();
        let mut status = [0u16; 256];
        let length = GetWindowTextW(GetDlgItem(Some(hwnd), 1601).unwrap(), &mut status);
        assert!(
            String::from_utf16_lossy(&status[..usize::try_from(length).unwrap()])
                .contains("起始日期晚于结束日期"),
            "invalid range remains visible while monitoring refreshes"
        );
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40801)), None);
        let source = root.join("history_traffic.dat");
        fs::write(&source, b"lines: \"1\"\n2026/10/14 3\n").unwrap();
        recorder
            .import_legacy(
                &traffic_monitor_rs::history::LegacyHistoryImport::read(&source).unwrap(),
            )
            .unwrap();
        window.refresh(&state(&recorder)).unwrap();
        wait_for_cell(hwnd, 1, 1, "未知");
        wait_for_cell(hwnd, 1, 3, "3.00 KiB");
        let calendar = GetDlgItem(Some(hwnd), 1905).unwrap();
        let october = windows::Win32::Foundation::SYSTEMTIME {
            wYear: 2026,
            wMonth: 10,
            wDay: 15,
            ..Default::default()
        };
        SendMessageW(
            calendar,
            MCM_SETCURSEL,
            None,
            Some(LPARAM((&raw const october) as isize)),
        );
        let view = GetDlgItem(Some(hwnd), 1900).unwrap();
        SendMessageW(view, CB_SETCURSEL, Some(WPARAM(1)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x076c | ((CBN_SELCHANGE as usize) << 16))),
            None,
        );
        wait_for_cell(hwnd, 16, 3, "150 B");
        wait_for_cell(hwnd, 17, 3, "3.00 KiB");
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 31);
        let mut summary = [0u16; 512];
        let length = GetWindowTextW(GetDlgItem(Some(hwnd), 1906).unwrap(), &mut summary);
        assert!(
            String::from_utf16_lossy(&summary[..usize::try_from(length).unwrap()])
                .contains("合计 3.14 KiB")
        );
        let december = windows::Win32::Foundation::SYSTEMTIME {
            wYear: 2025,
            wMonth: 12,
            wDay: 31,
            ..Default::default()
        };
        SendMessageW(
            calendar,
            MCM_SETCURSEL,
            None,
            Some(LPARAM((&raw const december) as isize)),
        );
        let selection = NMSELCHANGE {
            nmhdr: NMHDR {
                hwndFrom: calendar,
                idFrom: 1905,
                code: MCN_SELCHANGE,
            },
            stSelStart: december,
            stSelEnd: december,
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(1905)),
            Some(LPARAM((&raw const selection) as isize)),
        );
        wait_for_cell(hwnd, 0, 0, "2025-12-31");
        wait_for_cell(hwnd, 0, 3, "无记录");
        MoveWindow(hwnd, 0, 0, 760, 600, true).unwrap();
        let mut selected_bounds = windows::Win32::Foundation::RECT::default();
        let mut paging_bounds = windows::Win32::Foundation::RECT::default();
        GetWindowRect(
            GetDlgItem(Some(hwnd), 1909).unwrap(),
            &raw mut selected_bounds,
        )
        .unwrap();
        GetWindowRect(
            GetDlgItem(Some(hwnd), 40802).unwrap(),
            &raw mut paging_bounds,
        )
        .unwrap();
        assert!(
            selected_bounds.bottom < paging_bounds.top,
            "calendar details remain above the paging controls at minimum size"
        );
        // Restore list mode and sort by total using the native header notification.
        SendMessageW(view, CB_SETCURSEL, Some(WPARAM(0)), None);
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x076c | ((CBN_SELCHANGE as usize) << 16))),
            None,
        );
        let header = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 1600,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 3,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(1600)),
            Some(LPARAM((&raw const header) as isize)),
        );
        wait_for_cell(hwnd, 0, 3, "3.00 KiB");
        MoveWindow(hwnd, 0, 0, 760, 600, true).unwrap();
        let mut bounds = windows::Win32::Foundation::RECT::default();
        GetClientRect(list, &raw mut bounds).unwrap();
        assert!(bounds.right >= 600 && bounds.bottom >= 200);
        let saved = traffic_monitor_rs::history_browser::BrowserSettings::load(&root).unwrap();
        assert!(!saved.calendar);
        assert_eq!(
            saved.sort,
            traffic_monitor_rs::history_browser::SortColumn::Total
        );
        assert_eq!(
            recorder
                .rows()
                .iter()
                .map(traffic_monitor_rs::history::DailyTraffic::total_bytes)
                .sum::<u64>(),
            3222
        );
        let mut rows = Vec::new();
        'years: for year in 1700..=2100 {
            for month in 1..=12 {
                for day in 1..=31 {
                    if let Some(date) = LocalDate::new(year, month, day) {
                        rows.push(traffic_monitor_rs::history::DailyTraffic {
                            date,
                            upload_bytes: 0,
                            download_bytes: u64::try_from(rows.len() + 1).unwrap(),
                            unknown_direction_bytes: 0,
                        });
                        if rows.len() == 100_000 {
                            break 'years;
                        }
                    }
                }
            }
        }
        let mut long = HistorySnapshot {
            rows,
            status: "long fixture saved".into(),
            error: None,
        };
        let began = std::time::Instant::now();
        window.refresh(&long).unwrap();
        assert!(
            began.elapsed() < Duration::from_secs(1),
            "long query is queued without waiting for grouping/sorting"
        );
        recorder
            .observe(&monitor.observe(sample(3, 1250)), date)
            .unwrap();
        assert_eq!(
            recorder.rows()[0].download_bytes,
            250,
            "sampling keeps recording while history query is pending"
        );
        wait_for_cell(hwnd, 0, 3, "97.65 KiB");
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 366);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40803)), None);
        wait_for_cell(hwnd, 0, 3, "97.29 KiB");
        for row in &mut long.rows {
            row.download_bytes += 7;
        }
        window.refresh(&long).unwrap();
        wait_for_cell(hwnd, 0, 3, "97.30 KiB");
        let mut page = [0u16; 128];
        let length = GetWindowTextW(GetDlgItem(Some(hwnd), 1907).unwrap(), &mut page);
        assert!(
            String::from_utf16_lossy(&page[..usize::try_from(length).unwrap()])
                .contains("第 2 / 274 页"),
            "new traffic keeps the browsed page"
        );
        fs::remove_file(root.join("history-view.json")).unwrap();
        fs::create_dir(root.join("history-view.json")).unwrap();
        SendMessageW(
            hwnd,
            WM_COMMAND,
            Some(WPARAM(0x076e | ((CBN_SELCHANGE as usize) << 16))),
            None,
        );
        let failures = window.diagnostics();
        assert!(
            failures
                .iter()
                .any(|failure| failure.message.contains("history-view.json")
                    && failure.windows_error.is_some()),
            "view save failure retains the actual Windows error code"
        );
        let _ = window.navigate(&MSG {
            message: WM_COMMAND,
            wParam: WPARAM(usize::from(history_window::OPEN_HISTORY)),
            ..Default::default()
        });
        drop(window);
        DestroyWindow(parent).unwrap();
        // Month-calendar/combo controls may retain thread-owned helper windows.
        // This dedicated child process releases its private desktop at exit;
        // it never switches the user's input desktop.
    }
    drop(recorder);
    fs::remove_dir_all(root).unwrap();
}

unsafe fn probe_history_dpi_layout(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::MapWindowPoints,
        UI::{Controls::MCM_GETMINREQRECT, HiDpi::*},
    };
    // SAFETY: the test owns this private window and synchronously queries its native geometry.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForWindow(hwnd);
        let list = GetDlgItem(Some(hwnd), 1600).unwrap();
        let mut rect = RECT::default();
        GetWindowRect(list, &raw mut rect).unwrap();
        let mut point = [POINT {
            x: rect.left,
            y: rect.top,
        }];
        MapWindowPoints(None, Some(hwnd), &mut point);
        assert_eq!(
            point[0].y,
            i32::try_from(dpi * 146 / 96).unwrap(),
            "history relayout lost the physical DPI scale"
        );
        let calendar = GetDlgItem(Some(hwnd), 1905).unwrap();
        GetWindowRect(calendar, &raw mut rect).unwrap();
        let mut required = RECT::default();
        SendMessageW(
            calendar,
            MCM_GETMINREQRECT,
            None,
            Some(LPARAM((&raw mut required) as isize)),
        );
        eprintln!("HISTORY DPI={dpi} calendar={rect:?} required={required:?}");
        assert!(
            rect.right - rect.left >= required.right && rect.bottom - rect.top >= required.bottom,
            "calendar was laid out before its DPI font was applied"
        );
        SetThreadDpiAwarenessContext(previous);
    }
}
