#![allow(
    unsafe_code,
    reason = "native settings checks use an invisible private desktop"
)]
#[allow(dead_code)]
#[path = "../src/notification_window.rs"]
mod notification_window;
use notification_window::NotificationWindow;
use traffic_monitor_rs::{
    history::LocalDate, monitor::MemoryReading, notifications::NotificationSettings,
};
use windows::{
    Win32::{
        Foundation::WPARAM,
        System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keep private desktop lifetime and UI interaction together"
)]
fn saved_controls_apply_immediately_and_closing_keeps_the_reminder_state() {
    if std::env::var_os("TM_REMINDER_UI_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "saved_controls_apply_immediately_and_closing_keeps_the_reminder_state",
                "--test-threads=1",
            ])
            .env("TM_REMINDER_UI_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-reminder-ui-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: this fresh child thread has no windows; the input desktop is never switched.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Reminder.Test.{}", std::process::id())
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
            w!("reminder fixture"),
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
        let window = NotificationWindow::create(parent, root.clone()).unwrap();
        assert!(
            traffic_monitor_rs::notifications::submit_to_tray(
                parent,
                9999,
                &traffic_monitor_rs::notifications::Notification {
                    title: "invalid fixture icon".into(),
                    message: "must fail without notification".into()
                }
            )
            .is_err()
        );
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.Notifications.v1"), None).unwrap();
        SendMessageW(
            GetDlgItem(Some(hwnd), 2000).unwrap(),
            BM_SETCHECK,
            Some(WPARAM(1)),
            None,
        );
        SetWindowTextW(GetDlgItem(Some(hwnd), 2001).unwrap(), w!("1")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40901)), None);
        assert!(
            NotificationSettings::load(&root)
                .unwrap()
                .traffic_tip_enable
        );
        assert_eq!(window.events().len(), 2);
        let date = LocalDate::new(2026, 10, 15).unwrap();
        let missing = MemoryReading::Unavailable { error_code: 5 };
        assert_eq!(window.evaluate(date, Some(1_048_576), missing).len(), 1);
        SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindowVisible(hwnd).as_bool());
        window.show();
        assert_eq!(
            window.evaluate(date, Some(2_097_152), missing),
            [] as [traffic_monitor_rs::notifications::Notification; 0]
        );
        SetWindowTextW(GetDlgItem(Some(hwnd), 2001).unwrap(), w!("0")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40901)), None);
        assert!(window.events()[0].error.is_some());
        assert_eq!(
            NotificationSettings::load(&root).unwrap().traffic_tip_value,
            1
        );
        assert_eq!(
            window.evaluate(date, Some(2_097_152), missing),
            [] as [traffic_monitor_rs::notifications::Notification; 0]
        );
        SendMessageW(
            GetDlgItem(Some(hwnd), 2000).unwrap(),
            BM_SETCHECK,
            Some(WPARAM(0)),
            None,
        );
        SetWindowTextW(GetDlgItem(Some(hwnd), 2001).unwrap(), w!("1")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40901)), None);
        assert!(
            !NotificationSettings::load(&root)
                .unwrap()
                .traffic_tip_enable
        );
        assert_eq!(
            window.evaluate(date, Some(0), missing),
            [] as [traffic_monitor_rs::notifications::Notification; 0]
        );
        assert_eq!(
            window.evaluate(date, Some(2_097_152), missing),
            [] as [traffic_monitor_rs::notifications::Notification; 0]
        );
        drop(window);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}
