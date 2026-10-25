#![allow(
    unsafe_code,
    reason = "owned windows and scalar messages on a private invisible desktop"
)]
#[allow(
    dead_code,
    reason = "fixture opens the existing target window, not every view operation"
)]
#[path = "../src/history_window.rs"]
mod history_window;
#[allow(
    dead_code,
    reason = "fixture opens the existing target window, not every view operation"
)]
#[path = "../src/network_details_window.rs"]
mod network_details_window;
#[allow(
    dead_code,
    reason = "fixture opens the existing target controls without sampling"
)]
#[path = "../src/settings_controls.rs"]
mod settings_controls;
#[allow(
    dead_code,
    reason = "the fixture exercises native shortcut settings, not app navigation"
)]
#[path = "../src/shortcut_window.rs"]
mod shortcut_window;
#[allow(
    dead_code,
    reason = "fixture opens the existing target window, not every view operation"
)]
#[path = "../src/skin_window.rs"]
mod skin_window;
use shortcut_window::ShortcutWindow;
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::{FloatingSettings, FloatingWindow},
    host_shortcuts::{Action, FLOATING_SHORTCUT_MESSAGE, Host, ShortcutStore},
};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one isolated native apply/cancel/save and gesture sequence"
)]
fn native_preferences_apply_each_host_cancel_edits_and_floating_gesture_posts_once() {
    if std::env::var_os("TM_SHORTCUT_NATIVE_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_preferences_apply_each_host_cancel_edits_and_floating_gesture_posts_once",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("TM_SHORTCUT_NATIVE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        print!("{}", String::from_utf8_lossy(&result.stdout));
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-shortcut-native-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: the fresh child associates only its test GUI thread with an owned invisible desktop.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name = wide(&format!("TrafficMonitor.Shortcuts.{}", std::process::id()));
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
            w!("shortcut targets"),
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
        let settings = ShortcutWindow::create(parent, root.clone()).unwrap();
        settings.show().unwrap();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.HostShortcuts.v1"), None).unwrap();
        let main = GetDlgItem(Some(hwnd), 45110).unwrap();
        let taskbar = GetDlgItem(Some(hwnd), 45120).unwrap();
        assert_eq!(SendMessageW(main, CB_GETCOUNT, None, None).0, 8);
        assert_eq!(SendMessageW(taskbar, CB_GETCOUNT, None, None).0, 7);
        let connection = network_details_window::NetworkDetailsWindow::create(parent).unwrap();
        let history =
            history_window::HistoryWindow::create_with_root(parent, root.clone()).unwrap();
        let skin = skin_window::SkinWindow::create(parent).unwrap();
        let controls = settings_controls::SettingsControls::create(
            parent,
            &DisplaySettings::default(),
            "fixture",
        )
        .unwrap();
        let mut targets = RealWindows {
            parent,
            connection: &connection,
            history: &history,
            skin: &skin,
            calls: 0,
        };
        for host in Host::ALL {
            for (action, class) in [
                (Action::Connection, w!("TrafficMonitorRs.NetworkDetails.v1")),
                (Action::History, w!("TrafficMonitorRs.History.v1")),
                (Action::Settings, w!("STATIC")),
            ] {
                let choice = traffic_monitor_rs::host_shortcuts::ShortcutChoice {
                    action,
                    program: std::path::PathBuf::default(),
                };
                traffic_monitor_rs::host_shortcuts::dispatch(host, &choice, &mut targets).unwrap();
                let target = if action == Action::Settings {
                    parent
                } else {
                    FindWindowW(class, None).unwrap()
                };
                assert!(IsWindowVisible(target).as_bool());
                let _ = ShowWindow(target, SW_HIDE);
                let count = targets.calls;
                traffic_monitor_rs::host_shortcuts::dispatch(host, &choice, &mut targets).unwrap();
                assert_eq!(targets.calls, count + 1);
                assert_eq!(
                    if action == Action::Settings {
                        parent
                    } else {
                        FindWindowW(class, None).unwrap()
                    },
                    target,
                    "the already constructed window is reused"
                );
                let _ = ShowWindow(target, SW_HIDE);
            }
        }
        traffic_monitor_rs::host_shortcuts::dispatch(
            Host::Floating,
            &traffic_monitor_rs::host_shortcuts::ShortcutChoice {
                action: Action::Skin,
                program: std::path::PathBuf::default(),
            },
            &mut targets,
        )
        .unwrap();
        assert!(
            IsWindowVisible(FindWindowW(w!("TrafficMonitorRs.SkinSettings.v1"), None).unwrap())
                .as_bool()
        );
        // Ordinary connection information queries local Win32 state only. Public-IP lookup is
        // a separate button that this fixture never invokes; no external endpoint is contacted.
        let mut pending = MSG::default();
        while PeekMessageW(
            &raw mut pending,
            Some(parent),
            WM_COMMAND,
            WM_COMMAND,
            PM_REMOVE,
        )
        .as_bool()
        {}
        for (host, combo, ordinal, command, expected) in [
            (
                Host::Floating,
                main,
                6,
                shortcut_window::APPLY_FLOATING,
                Action::Skin,
            ),
            (
                Host::Taskbar,
                taskbar,
                6,
                shortcut_window::APPLY_TASKBAR,
                Action::None,
            ),
        ] {
            SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(ordinal)), None);
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(usize::from(command))), None);
            let mut message = MSG::default();
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(parent),
                    WM_COMMAND,
                    WM_COMMAND,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.wParam.0, usize::from(command));
            settings.apply(host).unwrap();
            assert_eq!(
                ShortcutStore::new(&root).load(host).unwrap().action,
                expected
            );
            assert!(
                !PeekMessageW(
                    &raw mut message,
                    Some(parent),
                    WM_COMMAND,
                    WM_COMMAND,
                    PM_REMOVE
                )
                .as_bool()
            );
        }
        SendMessageW(main, CB_SETCURSEL, Some(WPARAM(4)), None);
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(45103)), None);
        settings.show().unwrap();
        assert_eq!(
            SendMessageW(main, CB_GETCURSEL, None, None).0,
            6,
            "cancelled edits reload from the committed main choice"
        );
        assert_eq!(SendMessageW(taskbar, CB_GETCURSEL, None, None).0, 6);
        let blocked = ShortcutStore::new(&root)
            .path(Host::Floating)
            .with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&blocked, "blocked").unwrap();
        SendMessageW(main, CB_SETCURSEL, Some(WPARAM(1)), None);
        assert!(settings.apply(Host::Floating).is_err());
        assert_eq!(
            ShortcutStore::new(&root)
                .load(Host::Floating)
                .unwrap()
                .action,
            Action::Skin
        );
        let view = FloatingWindow::create(
            parent,
            FloatingSettings::default(),
            DisplaySettings::default().content(None),
        )
        .unwrap();
        let mut message = MSG::default();
        SendMessageW(view.hwnd(), WM_LBUTTONUP, Some(WPARAM(0)), Some(LPARAM(0)));
        assert!(
            !PeekMessageW(
                &raw mut message,
                Some(parent),
                FLOATING_SHORTCUT_MESSAGE,
                FLOATING_SHORTCUT_MESSAGE,
                PM_REMOVE
            )
            .as_bool()
        );
        for gesture in [WM_LBUTTONDBLCLK, WM_NCLBUTTONDBLCLK] {
            SendMessageW(view.hwnd(), gesture, Some(WPARAM(0)), Some(LPARAM(0)));
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(parent),
                    FLOATING_SHORTCUT_MESSAGE,
                    FLOATING_SHORTCUT_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert!(
                !PeekMessageW(
                    &raw mut message,
                    Some(parent),
                    FLOATING_SHORTCUT_MESSAGE,
                    FLOATING_SHORTCUT_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
        }
        println!(
            "private_desktop=true; settings_dpi={}; floating_dpi={}; reused_real_window_dispatches={}; physical_mouse=false; public_ip_lookup=false; task_manager_launch=false",
            windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd),
            windows::Win32::UI::HiDpi::GetDpiForWindow(view.hwnd()),
            targets.calls
        );
        drop(view);
        drop(controls);
        drop(skin);
        drop(history);
        drop(connection);
        drop(settings);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}
struct RealWindows<'a> {
    parent: windows::Win32::Foundation::HWND,
    connection: &'a network_details_window::NetworkDetailsWindow,
    history: &'a history_window::HistoryWindow,
    skin: &'a skin_window::SkinWindow,
    calls: usize,
}
impl traffic_monitor_rs::host_shortcuts::ShortcutTargets for RealWindows<'_> {
    fn open(&mut self, target: traffic_monitor_rs::host_shortcuts::ExistingWindow) {
        use traffic_monitor_rs::host_shortcuts::ExistingWindow;
        self.calls += 1;
        match target {
            ExistingWindow::Connection => self.connection.show(),
            ExistingWindow::History => self.history.show(),
            ExistingWindow::Skin => self
                .skin
                .show(&traffic_monitor_rs::skins::SkinSettings::default()),
            ExistingWindow::Settings => {
                // SAFETY: the fixture owns this parent containing real native settings controls.
                unsafe {
                    let _ = ShowWindow(self.parent, SW_RESTORE);
                }
            }
        }
    }
    fn more_info(&mut self, _: Host) {
        panic!("more-info model is exercised separately");
    }
    fn task_manager(&mut self) {
        panic!("Task Manager launch is intentionally not invoked");
    }
    fn program(&mut self, _: &std::path::Path) {
        panic!("owned inert EXE launch is exercised separately");
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
