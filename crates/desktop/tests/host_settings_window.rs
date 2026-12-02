#![allow(
    unsafe_code,
    reason = "native source confirmation on a private invisible desktop"
)]
#[allow(
    dead_code,
    reason = "this fixture tests imported preference refresh, not other window actions"
)]
#[path = "../src/help_window.rs"]
mod help_window;
#[allow(
    dead_code,
    reason = "the desktop menu entry is exercised by the application runner"
)]
#[path = "../src/host_settings_window.rs"]
mod host_settings_window;
#[allow(
    dead_code,
    reason = "this fixture tests imported preference refresh, not other window actions"
)]
#[path = "../src/notification_window.rs"]
mod notification_window;
#[allow(
    dead_code,
    reason = "this fixture tests imported preference refresh, not other window actions"
)]
#[path = "../src/settings_controls.rs"]
mod settings_controls;
use host_settings_window::HostSettingsWindow;
use std::{
    fs,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    display_settings::SettingsStore, host_settings::HostSettingsStore, user_data::UserData,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::StationsAndDesktops::*,
    UI::WindowsAndMessaging::*,
};
use windows_strings::{PCWSTR, w};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one child-desktop source confirmation and runtime application sequence"
)]
fn native_source_confirmation_cancel_commit_and_result_preserve_original_file() {
    if std::env::var_os("TM_HOST_CONFIG_VIEW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_source_confirmation_cancel_commit_and_result_preserve_original_file",
                "--test-threads=1",
            ])
            .env("TM_HOST_CONFIG_VIEW_CHILD", "1")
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
        "tm-host-config-ui-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let source = root.join("config.ini");
    let bytes=b"[general]\nmonitor_time_span=500\ncheck_update_when_start=false\n[task_bar]\ntbar_display_item=2051\nitem_order=7,1,0\n[config]\nskin_selected=Future\n[notify_tip]\nmemory_usage_tip_enable=true\nmemory_tip_value=90\n";
    fs::write(&source, bytes).unwrap();
    let data = UserData::open_at(root.join("rust-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    // SAFETY: this child switches only its own GUI thread to a newly owned invisible desktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.HostConfig.Test.{}", std::process::id())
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
            w!("config fixture"),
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
        let window = HostSettingsWindow::create(parent).unwrap();
        window.show();
        let notifications =
            notification_window::NotificationWindow::create(parent, data.root().to_owned())
                .unwrap();
        let controls = settings_controls::SettingsControls::create(
            parent,
            &traffic_monitor_rs::display_settings::DisplaySettings::default(),
            "fixture",
        )
        .unwrap();
        let help = help_window::HelpWindow::create(parent, data.root().to_owned()).unwrap();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.HostSettingsImport.v1"), None).unwrap();
        assert!(GetDlgItem(Some(hwnd), 2203).is_ok());
        let set_source = |path: &std::path::Path| {
            traffic_monitor_rs::file_pickers::browse_native(hwnd, 2200, 2201, |_| {
                Ok(Some(path.to_path_buf()))
            });
        };
        set_source(&root.join("missing-config.ini"));
        assert!(
            window
                .confirmed_snapshot(&store)
                .err()
                .unwrap()
                .to_string()
                .contains("missing-config.ini")
        );
        set_source(&source);
        let read = |id| {
            let mut text = [0_u16; 2048];
            let length = GetWindowTextW(GetDlgItem(Some(hwnd), id).unwrap(), &mut text);
            String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()])
        };
        let selected = read(2200);
        let status = read(2201);
        traffic_monitor_rs::file_pickers::browse_native(hwnd, 2200, 2201, |_| Ok(None));
        assert_eq!(read(2200), selected);
        assert_eq!(read(2201), status);
        let error = windows_result::Error::from_hresult(windows::Win32::Foundation::E_ACCESSDENIED);
        traffic_monitor_rs::file_pickers::browse_native(hwnd, 2200, 2201, |_| Err(error.clone()));
        assert_eq!(read(2200), selected);
        assert_eq!(read(2201), error.to_string());
        for button in [IDNO, IDYES] {
            let native_desktop = desktop.0 as usize;
            let dialog_driver = std::thread::spawn(move || {
                SetThreadDesktop(HDESK(native_desktop as *mut _)).unwrap();
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    if let Ok(dialog) = FindWindowW(w!("#32770"), w!("确认原版配置来源与覆盖规则"))
                    {
                        PostMessageW(
                            Some(dialog),
                            WM_COMMAND,
                            WPARAM(usize::try_from(button.0).unwrap()),
                            LPARAM(0),
                        )
                        .unwrap();
                        break;
                    }
                    assert!(Instant::now() < deadline, "confirmation dialog missing");
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
            let confirmed = window.confirmed_snapshot(&store).unwrap();
            dialog_driver.join().unwrap();
            if button == IDNO {
                assert!(confirmed.is_none());
                assert!(SettingsStore::new(&data).load().unwrap().used_defaults);
            } else {
                let (import, policy) = confirmed.unwrap();
                let result = store.commit(&import, policy).unwrap();
                window.set_result(&result.summary);
            }
        }
        let mut text = [0u16; 4096];
        let length = GetWindowTextW(GetDlgItem(Some(hwnd), 2201).unwrap(), &mut text);
        let result = String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()]);
        assert!(
            result.contains("导入完成")
                && result.contains("skin_selected")
                && result.contains("已保存"),
            "{result}"
        );
        assert_eq!(
            SettingsStore::new(&data)
                .load()
                .unwrap()
                .settings
                .refresh_ms(),
            500
        );
        controls.set_settings(&SettingsStore::new(&data).load().unwrap().settings);
        assert_eq!(controls.read().unwrap().refresh_ms(), 500);
        assert_eq!(
            controls.read().unwrap().items(),
            &[
                traffic_monitor_rs::display_settings::MonitorItem::CpuFrequency,
                traffic_monitor_rs::display_settings::MonitorItem::Download,
                traffic_monitor_rs::display_settings::MonitorItem::Upload,
            ]
        );
        notifications.reload().unwrap();
        assert_eq!(
            notifications
                .evaluate(
                    traffic_monitor_rs::history::LocalDate::new(2026, 10, 17).unwrap(),
                    None,
                    traffic_monitor_rs::monitor::MemoryReading::Available {
                        used_bytes: 95,
                        total_bytes: 100
                    }
                )
                .len(),
            1
        );
        help.reload().unwrap();
        let help_hwnd = FindWindowW(w!("TrafficMonitorRs.Help.v1"), None).unwrap();
        assert_eq!(
            SendMessageW(
                GetDlgItem(Some(help_hwnd), 1101).unwrap(),
                BM_GETCHECK,
                None,
                None
            )
            .0,
            0
        );
        SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindowVisible(hwnd).as_bool());
        window.show();
        let _ = window.navigate(&MSG::default());
        drop(help);
        drop(notifications);
        drop(window);
        DestroyWindow(parent).unwrap();
        // The isolated subprocess owns this desktop until exit. Windows may keep
        // GUI helper windows on the test thread after its explicit controls close;
        // staying attached avoids an unrelated ERROR_BUSY while the OS reclaims it.
    }
    assert_eq!(fs::read(&source).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}
