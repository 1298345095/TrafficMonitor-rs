#![allow(
    unsafe_code,
    reason = "actual language settings controls on a child-owned invisible desktop"
)]
#[path = "../src/language_window.rs"]
#[allow(
    dead_code,
    reason = "desktop command/navigation are exercised by production, not this fixture"
)]
mod language_window;
#[path = "../src/settings_controls.rs"]
#[allow(
    dead_code,
    reason = "this fixture inspects initial production display controls only"
)]
mod settings_controls;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::localization::{self, LanguageSession, LanguageSettings, LanguageStore};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

fn text(hwnd: HWND) -> String {
    // SAFETY: this test reads only its own live child-window controls and owned buffer.
    unsafe {
        let mut value =
            vec![0_u16; usize::try_from(GetWindowTextLengthW(hwnd)).unwrap_or_default() + 1];
        let count = GetWindowTextW(hwnd, &mut value);
        String::from_utf16_lossy(&value[..usize::try_from(count).unwrap_or_default()])
    }
}

unsafe extern "system" fn collect_child_text(hwnd: HWND, parameter: LPARAM) -> windows::core::BOOL {
    // SAFETY: EnumChildWindows is synchronous and receives the pointer to our live owned vector.
    unsafe {
        (&mut *(parameter.0 as *mut Vec<String>)).push(text(hwnd));
    }
    windows::core::BOOL(1)
}

#[test]
fn native_language_choice_is_saved_for_a_new_process_and_english_controls_fit() {
    let Ok(phase) = std::env::var("TM_LANGUAGE_WINDOW_CHILD") else {
        let root = std::env::temp_dir().join(format!(
            "tm-language-window-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        LanguageStore::new(&root)
            .save(&LanguageSettings::for_language("en-US").unwrap())
            .unwrap();
        for phase in ["english-save", "chinese-restart"] {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "native_language_choice_is_saved_for_a_new_process_and_english_controls_fit",
                    "--test-threads=1",
                ])
                .env("TM_LANGUAGE_WINDOW_CHILD", phase)
                .env("TM_LANGUAGE_WINDOW_ROOT", &root)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        fs::remove_dir_all(root).unwrap();
        return;
    };
    let root = PathBuf::from(std::env::var_os("TM_LANGUAGE_WINDOW_ROOT").unwrap());
    let store = LanguageStore::new(&root);
    localization::initialize(LanguageSession::start(&store, "zh-CN").unwrap()).unwrap();
    // SAFETY: this fresh child GUI thread selects a newly owned invisible desktop only;
    // it never calls SwitchDesktop or creates windows on the current input desktop.
    unsafe {
        let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Language.Test.{}", std::process::id())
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
            w!("language fixture"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            1200,
            1100,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let window = language_window::LanguageWindow::create(parent, root).unwrap();
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.Language.v1"), None).unwrap();
        if phase == "english-save" {
            let _controls = settings_controls::SettingsControls::create(
                parent,
                &traffic_monitor_rs::display_settings::DisplaySettings::default(),
                "Native fixture",
            )
            .unwrap();
            let mut captions = Vec::<String>::new();
            let _ = EnumChildWindows(
                Some(parent),
                Some(collect_child_text),
                LPARAM((&raw mut captions) as isize),
            );
            assert!(
                captions
                    .iter()
                    .any(|caption| caption == "Taskbar display settings"),
                "{captions:?}"
            );
            assert!(
                captions.iter().all(|caption| !caption
                    .chars()
                    .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))),
                "untranslated built-in main settings: {captions:?}"
            );
            assert_eq!(text(hwnd), "Language");
            assert_eq!(
                text(GetDlgItem(Some(hwnd), 2901).unwrap()),
                "Save for next start"
            );
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client).unwrap();
            let mut origin = windows::Win32::Foundation::POINT::default();
            ClientToScreen(hwnd, &mut origin).ok().unwrap();
            for id in [2900, 2901, 2902, 2903, 2904] {
                let mut bounds = RECT::default();
                GetWindowRect(GetDlgItem(Some(hwnd), id).unwrap(), &mut bounds).unwrap();
                assert!(
                    bounds.left >= origin.x
                        && bounds.top >= origin.y
                        && bounds.right <= origin.x + client.right
                        && bounds.bottom <= origin.y + client.bottom,
                    "control {id}: {bounds:?}"
                );
            }
            SendMessageW(
                GetDlgItem(Some(hwnd), 2900).unwrap(),
                CB_SETCURSEL,
                Some(WPARAM(1)),
                None,
            );
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2901)), Some(LPARAM(0)));
            assert_eq!(store.load().unwrap().requested(), "zh-CN");
            assert_eq!(localization::active_language(), "en-US");
            assert!(
                text(GetDlgItem(Some(hwnd), 2902).unwrap())
                    .contains("Saved; the language will apply on the next start")
            );
        } else {
            assert_eq!(localization::active_language(), "zh-CN");
            assert_eq!(text(hwnd), "界面语言");
        }
        drop(window);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(original).unwrap();
        CloseDesktop(desktop).unwrap();
    }
}
