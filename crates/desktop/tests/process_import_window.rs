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
use traffic_monitor_rs::process_import::{ImportReply, PreparedImport, SettingsPolicy};
fn prepared(window: &process_import_window::ProcessImportWindow) -> PreparedImport {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if let Some(ImportReply::Prepared(prepared)) = window.poll().unwrap() {
            return *prepared;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}
use windows::Win32::{
    System::{
        StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::*,
};
use windows_strings::{PCWSTR, w};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private-desktop lifetime checks selected sources and fresh locale controls"
)]
fn selected_native_source_previews_each_file_and_preserves_override_choice() {
    if std::env::var_os("TM_IMPORT20_CHILD").is_none() {
        for locale in ["en-US", "zh-CN"] {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "selected_native_source_previews_each_file_and_preserves_override_choice",
                    "--test-threads=1",
                ])
                .env("TM_IMPORT20_CHILD", "1")
                .env("TM_IMPORT20_LOCALE", locale)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-import-window-{}", std::process::id()));
    let source = root.join("selected");
    let target = root.join("native");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    let language = traffic_monitor_rs::localization::LanguageStore::new(&target);
    let locale = std::env::var("TM_IMPORT20_LOCALE").unwrap();
    let english = locale == "en-US";
    language
        .save(&traffic_monitor_rs::localization::LanguageSettings::for_language(&locale).unwrap())
        .unwrap();
    traffic_monitor_rs::localization::initialize(
        traffic_monitor_rs::localization::LanguageSession::start(&language, "en-US").unwrap(),
    )
    .unwrap();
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
        let browse = GetDlgItem(Some(hwnd), 3903).unwrap();
        let button = GetDlgItem(
            Some(hwnd),
            i32::from(process_import_window::PREVIEW_PROCESS_IMPORT),
        )
        .unwrap();
        let mut label = [0u16; 128];
        let count = GetWindowTextW(button, &mut label);
        assert_eq!(
            String::from_utf16_lossy(&label[..usize::try_from(count).unwrap()]),
            if english {
                "Preview and confirm import"
            } else {
                "预览并确认导入"
            }
        );
        let path: Vec<_> = source
            .to_str()
            .unwrap()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        SetWindowTextW(source_control, PCWSTR(path.as_ptr())).unwrap();
        window.begin_preview(&target, 144).unwrap();
        assert!(!windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(browse).as_bool());
        SendMessageW(hwnd, WM_CLOSE, None, None);
        window.cancel_preview();
        assert!(windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(browse).as_bool());
        assert!(window.poll().unwrap().is_none());
        assert!(!target.join("process-import-settings.json").exists());
        window.begin_preview(&target, 144).unwrap();
        let preview = prepared(&window);
        let summary = preview.summary;
        assert!(summary.contains(if english { "protected" } else { "保护" }));
        assert!(summary.contains("history.dat"));
        assert!(summary.contains("short read"));
        assert!(!summary.contains("fixture-secret"));
        assert!(
            process_import_window::confirmation_text(&summary).contains(if english {
                "Confirm import of these recognized snapshots?"
            } else {
                "确认导入以上已识别的快照？"
            })
        );
        window.cancel_preview();
        SendMessageW(
            GetDlgItem(Some(hwnd), 3902).unwrap(),
            BM_SETCHECK,
            Some(windows::Win32::Foundation::WPARAM(1)),
            None,
        );
        window.begin_preview(&target, 144).unwrap();
        let preview = prepared(&window);
        let summary = preview.summary;
        let import = preview.import;
        assert!(summary.contains(if english {
            "applied: process-ranking-settings.json"
        } else {
            "已应用：process-ranking-settings.json"
        }));
        assert!(import.history.is_err());
        import
            .settings
            .unwrap()
            .commit(&target, SettingsPolicy::ReplaceNative)
            .unwrap();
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
