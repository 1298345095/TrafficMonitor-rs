#![allow(
    unsafe_code,
    reason = "actual language settings controls on a child-owned invisible desktop"
)]
#[path = "../src/history_window.rs"]
#[allow(
    dead_code,
    reason = "fixture checks actual English history date-row geometry only"
)]
mod history_window;
#[path = "../src/language_window.rs"]
#[allow(
    dead_code,
    reason = "desktop command/navigation are exercised by production, not this fixture"
)]
mod language_window;
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture inspects English production controls without invoking actions"
)]
mod process_details_window;
#[path = "../src/settings_controls.rs"]
#[allow(
    dead_code,
    reason = "this fixture inspects initial production display controls only"
)]
mod settings_controls;

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::localization::{self, LanguageSession, LanguageSettings, LanguageStore};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            ClientToScreen, GetDC, GetTextExtentPoint32W, HGDIOBJ, ReleaseDC, SelectObject,
        },
        System::StationsAndDesktops::*,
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
#[allow(
    clippy::too_many_lines,
    reason = "one child-owned native lifecycle verifies English controls and restart persistence"
)]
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
    // SAFETY: this child owns the invisible desktop and keeps its handle open until the GUI
    // thread exits. The test thread never selects it or calls SwitchDesktop.
    unsafe {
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
        let desktop_value = desktop.0 as usize;
        let gui =
            std::thread::spawn(move || run_language_window_child(&root, &phase, desktop_value))
                .join();
        CloseDesktop(desktop).unwrap();
        gui.unwrap();
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one GUI thread retains the English controls and restart persistence assertions"
)]
fn run_language_window_child(root: &Path, phase: &str, desktop_value: usize) {
    let store = LanguageStore::new(root);
    // SAFETY: desktop_value is this child's owned desktop handle; its owner joins this thread
    // before closing it. All HWNDs stay on this thread. Native text/OLE helper windows can
    // outlive the application HWNDs, so thread exit, rather than SetThreadDesktop restoration,
    // completes their lifetime before the owner asserts that CloseDesktop succeeds.
    unsafe {
        let desktop = HDESK(desktop_value as *mut _);
        SetThreadDesktop(desktop).unwrap();
        let prior_dpi = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        assert!(!prior_dpi.is_invalid());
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
            for expected in [
                "Display items and order",
                "Units and refresh",
                "GPU monitoring",
                "Disk monitoring",
            ] {
                assert!(
                    captions.iter().any(|caption| caption == expected),
                    "{captions:?}"
                );
            }
            assert!(
                captions.iter().all(|caption| !caption
                    .chars()
                    .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))),
                "untranslated built-in main settings: {captions:?}"
            );
            let controller = traffic_monitor_rs::process_monitor::ProcessMonitorController::start();
            let model = std::rc::Rc::new(std::cell::RefCell::new(
                traffic_monitor_rs::process_details::ProcessDetailsModel::default(),
            ));
            let details = process_details_window::ProcessDetailsWindow::create(
                parent,
                root.to_path_buf(),
                model,
                controller.handle(),
            )
            .unwrap();
            let details_hwnd = details.hwnd();
            details.show();
            assert_eq!(
                text(details_hwnd),
                "TrafficMonitor Rust — Live process details"
            );
            let mut detail_captions = Vec::<String>::new();
            let _ = EnumChildWindows(
                Some(details_hwnd),
                Some(collect_child_text),
                LPARAM((&raw mut detail_captions) as isize),
            );
            assert!(
                detail_captions.iter().all(|caption| !caption
                    .chars()
                    .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))),
                "untranslated detail controls: {detail_captions:?}"
            );
            assert!(
                text(GetDlgItem(Some(details_hwnd), 2807).unwrap())
                    .contains("Right-click a specific member")
            );
            for id in [2802, 2803, 2804, 2808] {
                let control = GetDlgItem(Some(details_hwnd), id).unwrap();
                let caption = text(control).encode_utf16().collect::<Vec<_>>();
                let dc = GetDC(Some(control));
                let font = HGDIOBJ(SendMessageW(control, WM_GETFONT, None, None).0 as *mut _);
                let previous = SelectObject(dc, font);
                let mut extent = SIZE::default();
                GetTextExtentPoint32W(dc, &caption, &raw mut extent)
                    .ok()
                    .unwrap();
                let _ = SelectObject(dc, previous);
                let _ = ReleaseDC(Some(control), dc);
                let mut bounds = RECT::default();
                GetClientRect(control, &raw mut bounds).unwrap();
                let padding = if id == 2808 { 24 } else { 12 };
                assert!(
                    extent.cx + padding <= bounds.right,
                    "English button {id} clipped: text={extent:?} client={bounds:?}"
                );
            }
            for (id, count) in [(2800, 10), (2806, 5)] {
                let list = GetDlgItem(Some(details_hwnd), id).unwrap();
                for index in 0..count {
                    let mut buffer = [0_u16; 256];
                    let mut column = windows::Win32::UI::Controls::LVCOLUMNW {
                        mask: windows::Win32::UI::Controls::LVCF_TEXT,
                        pszText: windows::core::PWSTR(buffer.as_mut_ptr()),
                        cchTextMax: 256,
                        ..Default::default()
                    };
                    assert_ne!(
                        SendMessageW(
                            list,
                            windows::Win32::UI::Controls::LVM_GETCOLUMNW,
                            Some(WPARAM(index)),
                            Some(LPARAM((&raw mut column) as isize))
                        )
                        .0,
                        0
                    );
                    let caption = String::from_utf16_lossy(
                        &buffer[..buffer.iter().position(|c| *c == 0).unwrap()],
                    );
                    assert!(
                        !caption.is_empty()
                            && !caption
                                .chars()
                                .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)),
                        "untranslated header: {caption}"
                    );
                }
            }
            drop(details);
            drop(controller);
            let history =
                history_window::HistoryWindow::create_with_root(parent, root.to_path_buf())
                    .unwrap();
            let history_hwnd = FindWindowW(w!("TrafficMonitorRs.History.v1"), None).unwrap();
            assert_eq!(text(GetDlgItem(Some(history_hwnd), 1911).unwrap()), "From");
            let date_controls = [1911, 1903, 1912, 1904, 40800, 40801].map(|id| {
                let mut rect = RECT::default();
                GetWindowRect(GetDlgItem(Some(history_hwnd), id).unwrap(), &raw mut rect).unwrap();
                (id, rect)
            });
            for pair in date_controls.windows(2) {
                assert!(
                    pair[0].1.right <= pair[1].1.left,
                    "history date row overlaps: {pair:?}"
                );
            }
            drop(history);
            assert_eq!(text(hwnd), "Language");
            assert_eq!(
                text(GetDlgItem(Some(hwnd), 2901).unwrap()),
                "Save for next start"
            );
            let mut client = RECT::default();
            GetClientRect(hwnd, &raw mut client).unwrap();
            let mut origin = windows::Win32::Foundation::POINT::default();
            ClientToScreen(hwnd, &raw mut origin).ok().unwrap();
            for id in [2900, 2901, 2902, 2903, 2904] {
                let mut bounds = RECT::default();
                GetWindowRect(GetDlgItem(Some(hwnd), id).unwrap(), &raw mut bounds).unwrap();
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
            // A confirmed Host import can change the next-start preference after this window was
            // created. Reopening must show that pending value, including an unsupported saved tag.
            let data = traffic_monitor_rs::user_data::UserData::open_at(root).unwrap();
            let source = root.join("reopen-language.ini");
            fs::write(
                &source,
                b"[general]\nlanguage=fr-CA|French Canada|Fixture\n",
            )
            .unwrap();
            let import =
                traffic_monitor_rs::host_settings::HostSettingsImport::read(&source).unwrap();
            traffic_monitor_rs::host_settings::HostSettingsStore::new(&data)
                .commit(
                    &import,
                    traffic_monitor_rs::host_settings::ReimportPolicy::ReplaceChanges,
                )
                .unwrap();
            SendMessageW(hwnd, WM_CLOSE, None, None);
            window.show();
            assert_eq!(store.load().unwrap().requested(), "fr-CA");
            assert_eq!(
                SendMessageW(
                    GetDlgItem(Some(hwnd), 2900).unwrap(),
                    CB_GETCURSEL,
                    None,
                    None
                )
                .0,
                3
            );
            assert!(text(GetDlgItem(Some(hwnd), 2904).unwrap()).contains("fr-CA"));
            assert_eq!(localization::active_language(), "en-US");
            SendMessageW(
                GetDlgItem(Some(hwnd), 2900).unwrap(),
                CB_SETCURSEL,
                Some(WPARAM(1)),
                None,
            );
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(2901)), Some(LPARAM(0)));
            assert_eq!(store.load().unwrap().requested(), "zh-CN");
        } else {
            assert_eq!(localization::active_language(), "zh-CN");
            assert_eq!(text(hwnd), "界面语言");
        }
        drop(window);
        DestroyWindow(parent).unwrap();
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(prior_dpi);
    }
}
