#![allow(
    unsafe_code,
    reason = "refresh scheduler fixture uses a private non-input desktop"
)]
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture exercises the production window refresh scheduler"
)]
mod process_details_window;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessDetailsSettings},
    process_import::{ProcessSettingsImport, SettingsPolicy},
    process_monitor::ProcessMonitorController,
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

unsafe fn next_timer(hwnd: HWND, timeout: Duration) -> MSG {
    let deadline = Instant::now() + timeout;
    loop {
        let mut message = MSG::default(); // SAFETY: the initialized output belongs to this fixture UI thread.
        if unsafe { PeekMessageW(&raw mut message, Some(hwnd), WM_TIMER, WM_TIMER, PM_REMOVE) }
            .as_bool()
        {
            if message.hwnd == hwnd {
                return message;
            }
            // SAFETY: this child-control timer belongs to the same private fixture UI thread.
            unsafe {
                DispatchMessageW(&raw const message);
            }
        }
        assert!(
            Instant::now() < deadline,
            "details must schedule its own imported interval independently of the desktop's 250ms sampling timer"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private-desktop lifetime covers imported native timer delivery and live replacement"
)]
fn imported_refresh_period_drives_own_native_timer_and_reload_replaces_it() {
    if std::env::var_os("TM_REFRESH20_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "imported_refresh_period_drives_own_native_timer_and_reload_replaces_it",
                "--test-threads=1",
            ])
            .env("TM_REFRESH20_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!("tm-import-refresh-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    traffic_monitor_rs::geolocation::update::GeoUpdateSettings {
        enabled: false,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let source = root.join("selected.json");
    std::fs::write(&source, br#"{"refresh_ms":100}"#).unwrap();
    ProcessSettingsImport::read(&source)
        .unwrap()
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    // SAFETY: child selects an owned invisible desktop before creating any windows; input desktop stays untouched.
    unsafe {
        let name: Vec<_> = format!("TM.Refresh20.{}", std::process::id())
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
            w!("private refresh fixture"),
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
        let window = process_details_window::ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::new(RefCell::new(ProcessDetailsModel::default())),
            controller.handle(),
        )
        .unwrap();
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        next_timer(hwnd, Duration::from_millis(600));
        let started = Instant::now();
        let message = next_timer(hwnd, Duration::from_millis(600));
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(220),
            "100ms must not wait for a 250ms desktop delivery: {elapsed:?}"
        );
        DispatchMessageW(&raw const message);
        for period in [200, 700] {
            std::fs::write(&source, format!("{{\"refresh_ms\":{period}}}")).unwrap();
            ProcessSettingsImport::read(&source)
                .unwrap()
                .commit(&root, SettingsPolicy::ReplaceNative)
                .unwrap();
            window.reload_settings().unwrap();
            // Drain an already queued old delivery and synchronize with the replacement timer.
            let queued = next_timer(hwnd, Duration::from_millis(u64::from(period) + 500));
            DispatchMessageW(&raw const queued);
            let first = next_timer(hwnd, Duration::from_millis(u64::from(period) + 500));
            DispatchMessageW(&raw const first);
            let start = Instant::now();
            let message = next_timer(hwnd, Duration::from_millis(u64::from(period) + 500));
            assert!(
                start.elapsed() >= Duration::from_millis(u64::from(period) * 3 / 4),
                "reload must replace the previous shorter timer"
            );
            DispatchMessageW(&raw const message);
            assert_eq!(
                ProcessDetailsSettings::load(&root).unwrap().refresh_ms,
                period
            );
            window.refresh();
        }
        drop(window);
        DestroyWindow(owner).unwrap();
        drop(controller);
    }
    std::fs::remove_dir_all(root).unwrap();
}
