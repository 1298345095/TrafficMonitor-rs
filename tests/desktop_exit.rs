#![allow(unsafe_code, reason = "native fixture on a private invisible desktop")]

#[allow(
    dead_code,
    reason = "production entry point and error dialog are not used by this runner"
)]
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/help_window.rs"]
mod help_window;
#[path = "../src/history_import_window.rs"]
mod history_import_window;
#[path = "../src/history_window.rs"]
mod history_window;
#[path = "../src/host_settings_window.rs"]
mod host_settings_window;
#[path = "../src/login_window.rs"]
mod login_window;
#[path = "../src/network_details_window.rs"]
mod network_details_window;
#[path = "../src/notification_window.rs"]
mod notification_window;
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[path = "../src/service_panel.rs"]
mod service_panel;
#[path = "../src/settings_controls.rs"]
mod settings_controls;

use std::{
    fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::user_data::UserData;
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

static REJECT_NOTIFICATION: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA {
        return LRESULT(isize::from(!REJECT_NOTIFICATION.load(Ordering::SeqCst)));
    }
    // SAFETY: forwards unchanged OS-supplied arguments.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "private desktop fixture timed out"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn log_text(directory: &std::path::Path) -> String {
    fs::read_dir(directory)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "log")
        })
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect()
}

#[test]
fn menu_exit_succeeds_after_notification_icon_recovers() {
    run_exit_scenario(false, false, false);
}

#[test]
fn menu_exit_reports_failure_when_the_normal_exit_marker_cannot_be_written() {
    run_exit_scenario(true, false, false);
}

#[test]
fn successful_import_logs_completed_when_source_and_value_contain_failure_word() {
    run_exit_scenario(false, true, false);
}

#[test]
fn committed_session_message_stops_desktop_after_cancelled_query_kept_it_running() {
    run_exit_scenario(false, false, true);
}

#[allow(
    clippy::too_many_lines,
    reason = "keep native desktop, shell and UI lifetimes together"
)]
fn run_exit_scenario(fail_exit_marker: bool, exercise_import: bool, session_ending: bool) {
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        let current = thread::current();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                current.name().unwrap(),
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_EXIT_CHILD", "1")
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
        "tm-desktop-exit-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("失败来源.ini");
    let source_bytes =
        "\u{feff}[general]\nmonitor_time_span=500\n[config]\nskin_selected=失败皮肤\n".as_bytes();
    if exercise_import {
        fs::write(&source, source_bytes).unwrap();
    }
    let driver_source = source.clone();
    let (ready_tx, ready_rx) = mpsc::channel();
    let shell = thread::spawn(move || {
        // SAFETY: fresh fixture thread has no windows; the input desktop is never switched.
        unsafe {
            let name: Vec<_> = format!("TrafficMonitor.Exit.Test.{}", std::process::id())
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
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                hInstance: instance,
                lpszClassName: w!("Shell_TrayWnd"),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&raw const class), 0);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                w!("fixture"),
                WS_POPUP,
                0,
                0,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .unwrap();
            ready_tx
                .send((desktop.0 as usize, GetCurrentThreadId()))
                .unwrap();
            let mut message = MSG::default();
            while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&raw const message);
            }
            DestroyWindow(hwnd).unwrap();
        }
    });
    let (desktop_handle, shell_thread) = ready_rx.recv().unwrap();
    // SAFETY: this fresh child test thread owns no windows and joins the private desktop only.
    unsafe { SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap() };
    let log_root = root.join("logs");
    let driver = thread::spawn(move || {
        // SAFETY: the driver creates no windows and joins the private desktop to locate its own UI.
        unsafe { SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap() };
        wait_until(|| log_text(&log_root).contains("operation=ready "));
        // SAFETY: the desktop is private; this exact class is the runner's controller window.
        let hwnd = unsafe { FindWindowW(w!("TrafficMonitorRs.Desktop.v1"), None).unwrap() };
        if exercise_import {
            // SAFETY: all controls and the modal confirmation are on this private desktop.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(
                        host_settings_window::OPEN_HOST_SETTINGS_IMPORT,
                    ))),
                    None,
                );
                let import =
                    FindWindowW(w!("TrafficMonitorRs.HostSettingsImport.v1"), None).unwrap();
                let text: Vec<_> = driver_source
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                SetWindowTextW(
                    GetDlgItem(Some(import), 2200).unwrap(),
                    PCWSTR(text.as_ptr()),
                )
                .unwrap();
                PostMessageW(
                    Some(import),
                    WM_COMMAND,
                    WPARAM(usize::from(
                        host_settings_window::PREVIEW_HOST_SETTINGS_IMPORT,
                    )),
                    LPARAM(0),
                )
                .unwrap();
                wait_until(|| FindWindowW(w!("#32770"), w!("确认原版配置来源与覆盖规则")).is_ok());
                let confirmation =
                    FindWindowW(w!("#32770"), w!("确认原版配置来源与覆盖规则")).unwrap();
                PostMessageW(
                    Some(confirmation),
                    WM_COMMAND,
                    WPARAM(usize::try_from(IDYES.0).unwrap()),
                    LPARAM(0),
                )
                .unwrap();
            }
            wait_until(|| log_text(&log_root).contains("module=host_settings operation=import "));
        }
        REJECT_NOTIFICATION.store(true, Ordering::SeqCst);
        wait_until(|| log_text(&log_root).contains("Shell_NotifyIconW(NIM_MODIFY) returned false"));
        REJECT_NOTIFICATION.store(false, Ordering::SeqCst);
        // SAFETY: sends the real shell reconstruction notification to the private runner.
        unsafe {
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            SendMessageW(hwnd, created, None, None);
        }
        wait_until(|| log_text(&log_root).contains("operation=tray_recovery "));
        // SAFETY: synthetic messages exercise only the runner's invisible desktop.
        // This verifies cancellation semantics; it is not evidence of a real logout.
        unsafe {
            assert_eq!(SendMessageW(hwnd, WM_QUERYENDSESSION, None, None).0, 1);
            SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(0)), None);
            assert!(IsWindow(Some(hwnd)).as_bool());
        }
        assert!(!log_text(&log_root).contains("result=stop_requested "));
        if fail_exit_marker {
            let marker = log_root.parent().unwrap().join("last-desktop-run");
            fs::remove_file(&marker).unwrap();
            fs::create_dir(marker).unwrap();
        }
        // SAFETY: this menu command destroys only the runner's private controller.
        unsafe {
            if session_ending {
                SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), None)
            } else {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40002)), None)
            }
        };
    });
    let result = desktop::run_with_data(&data);
    driver.join().unwrap();
    // SAFETY: the thread ID belongs to the live fixture; this stops only its message loop.
    unsafe { PostThreadMessageW(shell_thread, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap() };
    shell.join().unwrap();
    let log = log_text(&root.join("logs"));
    if exercise_import {
        let imported = log
            .lines()
            .find(|line| line.contains("module=host_settings operation=import "))
            .unwrap();
        assert!(
            imported.contains("level=INFO") && imported.contains("result=completed "),
            "{imported}"
        );
        assert_eq!(
            traffic_monitor_rs::display_settings::SettingsStore::new(&data)
                .load()
                .unwrap()
                .settings
                .refresh_ms(),
            500
        );
        assert_eq!(fs::read(source).unwrap(), source_bytes);
    }
    if fail_exit_marker {
        assert!(
            result
                .as_ref()
                .err()
                .is_some_and(|error| error.downcast_ref::<std::io::Error>().is_some()),
            "failed exit persistence must remain an error: {result:?}\n{log}"
        );
        assert!(root.join("last-desktop-run").is_dir());
    } else {
        assert!(
            result.is_ok(),
            "Menu Exit after recovery returned {result:?}\n{log}"
        );
        assert!(
            fs::read_to_string(root.join("last-desktop-run"))
                .unwrap()
                .starts_with("normal ")
        );
    }
    assert!(log.contains("operation=tray_tooltip "), "{log}");
    assert!(log.contains("operation=tray_recovery "), "{log}");
    assert!(
        log.contains(if session_ending {
            "operation=session_ending "
        } else {
            "operation=exit_requested "
        }),
        "{log}"
    );
    assert!(log.contains("result=stop_requested "), "{log}");
    assert!(log.contains("operation=normal_exit "), "{log}");
    fs::remove_dir_all(root).unwrap();
}
