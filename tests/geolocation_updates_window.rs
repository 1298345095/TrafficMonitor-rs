#![allow(
    unsafe_code,
    reason = "owned production window fixture on a private non-input desktop"
)]
#[path = "../src/geolocation_settings_window.rs"]
mod geolocation_settings_window;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    diagnostics::RunLog,
    geolocation::update::{GeoSources, GeoUpdateManager, GeoUpdateSettings},
    user_data::UserData,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, FindWindowW, GetDlgItem, GetWindowTextW, SendMessageW,
            SetWindowTextW, WINDOW_EX_STYLE, WM_COMMAND, WS_OVERLAPPEDWINDOW,
        },
    },
    core::{PCWSTR, w},
};

fn text(hwnd: HWND) -> String {
    let mut buffer = [0; 8192];
    // SAFETY: fixture owns the live control and bounded writable UTF-16 output.
    let length = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap()])
}
fn input(parent: HWND, id: i32, value: &str) {
    let value: Vec<_> = value.encode_utf16().chain(Some(0)).collect();
    // SAFETY: fixture's child HWND and terminated text stay live through synchronous copy.
    unsafe {
        SetWindowTextW(
            GetDlgItem(Some(parent), id).unwrap(),
            PCWSTR(value.as_ptr()),
        )
        .unwrap();
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep private desktop ownership and native save/feedback assertions in one fixture lifetime"
)]
fn private_settings_window_preserves_failed_edits_and_saves_proxy_interval_without_secret_logs() {
    assert_eq!(geolocation_settings_window::OPEN_GEO_DATABASE, 42600);
    if std::env::var_os("TM_GEODB_UI_CHILD").is_none() {
        for language in ["zh-CN", "en-US"] {
            let output = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "private_settings_window_preserves_failed_edits_and_saves_proxy_interval_without_secret_logs", "--nocapture", "--test-threads=1"]).env("TM_GEODB_UI_CHILD", "1").env("TM_GEODB_UI_LANGUAGE", language).output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-geodb-ui-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let language = std::env::var("TM_GEODB_UI_LANGUAGE").unwrap_or_else(|_| "zh-CN".into());
    let language_store = traffic_monitor_rs::localization::LanguageStore::new(&root);
    language_store
        .save(&traffic_monitor_rs::localization::LanguageSettings::for_language(&language).unwrap())
        .unwrap();
    traffic_monitor_rs::localization::initialize(
        traffic_monitor_rs::localization::LanguageSession::start(&language_store, "zh-CN").unwrap(),
    )
    .unwrap();
    let initial = GeoUpdateSettings {
        enabled: false,
        ..GeoUpdateSettings::default()
    };
    initial.save(&root).unwrap();
    let owner = Rc::new(RefCell::new(Some(
        GeoUpdateManager::with_sources(
            root.clone(),
            initial.clone(),
            GeoSources {
                ipv4: vec![],
                ipv6: vec![],
            },
        )
        .unwrap(),
    )));
    let log = Rc::new(RefCell::new(RunLog::start(&data).unwrap()));
    let log_path = log.borrow().path().to_owned();
    // SAFETY: child changes only its new windowless thread to a newly-created non-input desktop; never SwitchDesktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.GeoUpdates.Test.{}", std::process::id())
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
        let window = geolocation_settings_window::GeoDatabaseWindow::create(
            parent,
            root.clone(),
            Rc::clone(&owner),
        )
        .unwrap();
        window.set_log(Rc::clone(&log));
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.GeoDatabaseSettings.v1"), None).unwrap();
        if language == "en-US" {
            assert_eq!(
                text(GetDlgItem(Some(hwnd), 3600).unwrap()),
                "Enable geolocation and database updates"
            );
            assert_eq!(
                text(GetDlgItem(Some(hwnd), 42602).unwrap()),
                "Save and update now"
            );
            assert!(
                text(GetDlgItem(Some(hwnd), 3606).unwrap())
                    .contains("The current SOCKS5 implementation")
            );
        }
        input(hwnd, 3601, "0");
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(42601)), Some(LPARAM(0)));
        assert_eq!(GeoUpdateSettings::load(&root).unwrap(), initial);
        assert!(text(GetDlgItem(Some(hwnd), 3603).unwrap()).contains("1–365"));
        input(hwnd, 3601, "14");
        input(hwnd, 3602, "socks5://user:pass@127.0.0.1:1080");
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(42601)), Some(LPARAM(0)));
        let saved = GeoUpdateSettings::load(&root).unwrap();
        assert_eq!(saved.update_days, 14);
        assert_eq!(saved.proxy, "socks5://user:pass@127.0.0.1:1080");
        assert!(!saved.enabled);
        input(hwnd, 3602, "socks5://user:p%3Aa@127.0.0.1:1080");
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(42601)), Some(LPARAM(0)));
        assert_eq!(GeoUpdateSettings::load(&root).unwrap(), saved);
        assert!(text(GetDlgItem(Some(hwnd), 3603).unwrap()).contains(
            traffic_monitor_rs::localization::text("当前 SOCKS5 实现暂不支持凭据中的冒号")
        ));
        let status_control = GetDlgItem(Some(hwnd), 3603).unwrap();
        SendMessageW(
            status_control,
            windows::Win32::UI::Controls::EM_SETSEL,
            Some(WPARAM(10)),
            Some(LPARAM(20)),
        );
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            window.refresh();
            std::thread::sleep(Duration::from_millis(10));
        }
        let selection = SendMessageW(
            status_control,
            windows::Win32::UI::Controls::EM_GETSEL,
            None,
            None,
        )
        .0;
        assert_eq!(selection & 0xffff, 10);
        assert_eq!((selection >> 16) & 0xffff, 20);
        input(hwnd, 3602, "");
        let enabled = GetDlgItem(Some(hwnd), 3600).unwrap();
        SendMessageW(
            enabled,
            windows::Win32::UI::WindowsAndMessaging::BM_SETCHECK,
            Some(WPARAM(1)),
            None,
        );
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(42602)), None);
        assert!(GeoUpdateSettings::load(&root).unwrap().enabled);
        assert!(owner.borrow().as_ref().unwrap().status().running);
        SendMessageW(
            enabled,
            windows::Win32::UI::WindowsAndMessaging::BM_SETCHECK,
            Some(WPARAM(0)),
            None,
        );
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(42601)), None);
        assert!(!GeoUpdateSettings::load(&root).unwrap().enabled);
        assert!(!owner.borrow_mut().as_mut().unwrap().poll());
        let diagnostic = std::fs::read_to_string(log_path).unwrap();
        assert!(diagnostic.contains("module=geolocation-updates"));
        assert!(!diagnostic.contains("user:pass"));
        assert!(!diagnostic.contains("p%3Aa"));
        drop(window);
        DestroyWindow(parent).unwrap();
    }
    drop(owner);
    log.borrow_mut().normal_exit().unwrap();
    drop(log);
    std::fs::remove_dir_all(root).unwrap();
}
