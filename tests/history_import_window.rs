#![allow(
    unsafe_code,
    reason = "native import confirmation on a private invisible desktop"
)]
#[path = "../src/history_import_window.rs"]
mod history_import_window;
use history_import_window::HistoryImportWindow;
use std::{
    fs,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{history::HistoryRecorder, monitor::MonitorWorker};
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
    reason = "one isolated native import and persistence sequence"
)]
fn source_confirmation_import_result_and_restart_use_real_native_controls() {
    if std::env::var_os("TM_IMPORT_VIEW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "source_confirmation_import_result_and_restart_use_real_native_controls",
                "--test-threads=1",
            ])
            .env("TM_IMPORT_VIEW_CHILD", "1")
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
        "tm-import-ui-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let source = root.join("history_traffic.dat");
    let original = b"lines: \"2\"\n2026/10/14 1/2\n2026/10/13 3\n";
    fs::write(&source, original).unwrap();
    // SAFETY: this child has no windows yet and never switches the user's input desktop.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Import.Test.{}", std::process::id())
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
            w!("import fixture"),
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
        let window = HistoryImportWindow::create(parent).unwrap();
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.HistoryImport.v1"), None).unwrap();
        let missing = root.join("missing-history.dat");
        let missing_text: Vec<_> = missing
            .to_str()
            .unwrap()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        SetWindowTextW(
            GetDlgItem(Some(hwnd), 1800).unwrap(),
            PCWSTR(missing_text.as_ptr()),
        )
        .unwrap();
        let failure = window.confirmed_snapshot().unwrap_err();
        assert!(failure.message.contains("missing-history.dat"));
        assert_eq!(
            failure.windows_error,
            fs::read(&missing).unwrap_err().raw_os_error()
        );
        assert!(!root.join("host-traffic.json").exists());
        let source_text: Vec<_> = source
            .to_str()
            .unwrap()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        SetWindowTextW(
            GetDlgItem(Some(hwnd), 1800).unwrap(),
            PCWSTR(source_text.as_ptr()),
        )
        .unwrap();
        let native_desktop = desktop.0 as usize;
        let confirmer = std::thread::spawn(move || {
            SetThreadDesktop(HDESK(native_desktop as *mut _)).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Ok(dialog) = FindWindowW(w!("#32770"), w!("确认历史来源与合并规则"))
                {
                    PostMessageW(
                        Some(dialog),
                        WM_COMMAND,
                        WPARAM(IDYES.0 as usize),
                        LPARAM(0),
                    )
                    .unwrap();
                    break;
                }
                assert!(Instant::now() < deadline, "confirmation dialog missing");
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let import = window.confirmed_snapshot().unwrap().unwrap();
        confirmer.join().unwrap();
        assert!(import.summary().contains("方向未知 3072 B"));
        let worker = MonitorWorker::start_with_history(root.clone()).unwrap();
        worker.import_history(import);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(result) = worker.take_import_result() {
                window.set_result(&result.unwrap().summary);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut result = [0u16; 2048];
        let length = GetWindowTextW(GetDlgItem(Some(hwnd), 1801).unwrap(), &mut result);
        let result = String::from_utf16_lossy(&result[..usize::try_from(length).unwrap()]);
        assert!(
            result.contains("导入成功") && result.contains("6144 B"),
            "{result}"
        );
        SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindowVisible(hwnd).as_bool());
        window.show();
        let _ = window.navigate(&MSG {
            message: WM_COMMAND,
            wParam: WPARAM(usize::from(history_import_window::OPEN_HISTORY_IMPORT)),
            ..Default::default()
        });
        drop(worker);
        drop(window);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        let _ = CloseDesktop(desktop);
        let rows = HistoryRecorder::open(&root).unwrap().rows();
        assert_eq!(
            rows.iter()
                .find(|row| row.date.to_string() == "2026-10-13")
                .unwrap()
                .unknown_direction_bytes,
            3072
        );
        assert_eq!(fs::read(&source).unwrap(), original);
    }
    fs::remove_dir_all(root).unwrap();
}
