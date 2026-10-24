#![allow(
    unsafe_code,
    reason = "native import fixture confined to a private non-input desktop"
)]
#[path = "../src/process_import_window.rs"]
#[allow(
    dead_code,
    reason = "fixture exercises the production preview without opening a modal confirmation"
)]
mod process_import_window;
use windows::{
    Win32::{
        System::{
            StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

#[test]
fn selected_native_source_previews_each_file_and_preserves_override_choice() {
    if std::env::var_os("TM_IMPORT20_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "selected_native_source_previews_each_file_and_preserves_override_choice",
                "--test-threads=1",
            ])
            .env("TM_IMPORT20_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!("tm-import-window-{}", std::process::id()));
    let source = root.join("selected");
    let target = root.join("native");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(
        source.join("settings.json"),
        br#"{"popup_enabled":false,"geo_proxy":"fixture-secret"}"#,
    )
    .unwrap();
    std::fs::write(source.join("history.dat"), b"sh").unwrap();
    traffic_monitor_rs::process_ranking::ProcessRankingSettings::default()
        .save(&target)
        .unwrap();
    // SAFETY: the child selects a fresh non-input desktop before creating any native window.
    unsafe {
        let name: Vec<_> = format!("TM.Import20.{}", GetCurrentThreadId())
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
            w!("private import fixture"),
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
        let window = process_import_window::ProcessImportWindow::create(owner).unwrap();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessImport.v1"), None).unwrap();
        let source_control = GetDlgItem(Some(hwnd), 3900).unwrap();
        let path: Vec<_> = source
            .to_str()
            .unwrap()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        SetWindowTextW(source_control, PCWSTR(path.as_ptr())).unwrap();
        let (_, _, summary) = window.preview(&target, 144).unwrap();
        assert!(summary.contains("protected"));
        assert!(summary.contains("history.dat"));
        assert!(summary.contains("short read"));
        assert!(!summary.contains("fixture-secret"));
        SendMessageW(
            GetDlgItem(Some(hwnd), 3902).unwrap(),
            BM_SETCHECK,
            Some(windows::Win32::Foundation::WPARAM(1)),
            None,
        );
        let (import, policy, summary) = window.preview(&target, 144).unwrap();
        assert!(summary.contains("applied: process-ranking-settings.json"));
        assert!(import.history.is_err());
        import.settings.unwrap().commit(&target, policy).unwrap();
        assert!(
            !traffic_monitor_rs::process_ranking::ProcessRankingSettings::load(&target)
                .unwrap()
                .popup_enabled
        );
        drop(window);
        DestroyWindow(owner).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}
