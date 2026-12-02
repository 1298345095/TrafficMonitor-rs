#![allow(
    unsafe_code,
    reason = "owned native windows on a private non-input desktop"
)]
#[allow(
    dead_code,
    reason = "standalone fixture uses only relevant native entry points"
)]
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[allow(dead_code, reason = "fixture uses explicit show/apply entry points")]
#[path = "../src/process_ranking_window.rs"]
mod process_ranking_window;
use std::{cell::RefCell, rc::Rc};
use traffic_monitor_rs::{
    geolocation::GeoSettings,
    process_details::ProcessDetailsModel,
    process_import::{ProcessSettingsImport, SettingsPolicy},
    process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
    process_ranking::{ProcessRanking, ProcessRankingSettings, RankingColorMode},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, COLOR_WINDOWTEXT, GetBkColor, GetDC, GetPixel, GetSysColor, GetTextColor,
            RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_NOCHILDREN, RDW_UPDATENOW,
            RedrawWindow, ReleaseDC, UpdateWindow,
        },
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{
            Controls::{
                LVIS_FOCUSED, LVIS_SELECTED, LVITEMW, LVM_GETBKCOLOR, LVM_GETITEMCOUNT,
                LVM_GETITEMSTATE, LVM_GETTEXTCOLOR, LVM_SETITEMSTATE, LVN_COLUMNCLICK, NM_DBLCLK,
                NMHDR, NMITEMACTIVATE, NMLISTVIEW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};
const HISTORY_RANGE_CONTROL: usize = 2809;

#[test]
fn parent_repaint_preserves_already_painted_child_glyphs() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "saved_shared_mode_colors_new_details_without_changing_details_settings",
            "--nocapture",
        ])
        .env("TM_SHARED_THEME_CHILD", "1")
        .env("TM_SHARED_THEME_PAINT_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
}

unsafe fn native_text(window: HWND) -> String {
    let mut text = [0_u16; 2048];
    let count = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(count).unwrap()])
}

struct Pair {
    details: process_details_window::ProcessDetailsWindow,
    ranking: process_ranking_window::ProcessRankingWindow,
    preferences: Rc<RefCell<ProcessRankingSettings>>,
}
unsafe extern "system" fn pair_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: this fixture installs the pointer only during Pair's live boxed lifetime.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Pair;
    if message == WM_COMMAND && wp.0 == 42403 && !pointer.is_null() {
        let pair = unsafe { &*pointer };
        let mode = pair.preferences.borrow().color_mode;
        let details = pair.details.apply_color_mode(mode);
        let ranking = pair.ranking.apply_theme();
        return LRESULT(isize::from(details.is_err() || ranking.is_err()));
    }
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

#[test]
fn theme_resource_failure_keeps_both_native_views_usable_and_reports_partial_apply() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "saved_shared_mode_colors_new_details_without_changing_details_settings",
            "--nocapture",
        ])
        .env("TM_SHARED_THEME_CHILD", "1")
        .env("TM_SHARED_THEME_FAILURE_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private child keeps its paired HWND and durable preferences lifetime together"
)]
fn saved_shared_mode_colors_new_details_without_changing_details_settings() {
    if std::env::var_os("TM_SHARED_THEME_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "saved_shared_mode_colors_new_details_without_changing_details_settings",
                "--nocapture",
            ])
            .env("TM_SHARED_THEME_CHILD", "1")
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
    let root = std::env::temp_dir().join(format!("tm-shared-theme-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    GeoSettings { enabled: false }.save(&root).unwrap();
    if std::env::var_os("TM_SHARED_THEME_PAINT_CHILD").is_some() {
        use traffic_monitor_rs::localization::{
            self, LanguageSession, LanguageSettings, LanguageStore,
        };
        let store = LanguageStore::new(&root);
        store
            .save(&LanguageSettings::for_language("en-US").unwrap())
            .unwrap();
        localization::initialize(LanguageSession::start(&store, "zh-CN").unwrap()).unwrap();
    }
    ProcessRankingSettings {
        color_mode: RankingColorMode::Dark,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let controller = ProcessMonitorController::start();
    // SAFETY: this child owns all HWNDs on its fresh non-input desktop; no input or system settings change.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitorRs.SharedTheme.{}", std::process::id())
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
        let class = WNDCLASSW {
            lpfnWndProc: Some(pair_proc),
            lpszClassName: w!("TrafficMonitorRs.SharedThemeFixture"),
            ..Default::default()
        };
        RegisterClassW(&raw const class);
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("theme fixture"),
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
        let preferences = Rc::new(RefCell::new(ProcessRankingSettings::load(&root).unwrap()));
        if std::env::var_os("TM_SHARED_THEME_FAILURE_CHILD").is_some() {
            let pair = Box::new(Pair {
                details: process_details_window::with_theme_brush_failure_for_test(|| {
                    process_details_window::ProcessDetailsWindow::create(
                        parent,
                        root.clone(),
                        Rc::new(RefCell::new(ProcessDetailsModel::default())),
                        controller.handle(),
                    )
                })
                .expect("theme-only resource failure must preserve the details HWND"),
                ranking: process_ranking_window::with_theme_brush_failure_for_test(|| {
                    process_ranking_window::ProcessRankingWindow::create(
                        parent,
                        Rc::new(RefCell::new(ProcessRanking::default())),
                        Rc::clone(&preferences),
                        root.clone(),
                    )
                })
                .expect("theme-only resource failure must preserve the ranking HWND"),
                preferences,
            });
            SetWindowLongPtrW(parent, GWLP_USERDATA, (&raw const *pair) as isize);
            pair.details.show();
            pair.ranking.show();
            assert!(pair.details.background_for_test().0 > 0);
            assert_eq!(
                pair.details.background_for_test().1,
                Some(GetSysColor(COLOR_WINDOW)),
                "GPU backdrop must use the same readable fallback palette as native controls"
            );
            let list = GetDlgItem(Some(pair.details.hwnd()), 2800).unwrap();
            let ranking =
                FindWindowExW(None, None, w!("TrafficMonitorRs.ProcessRanking.v1"), None).unwrap();
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                isize::try_from(GetSysColor(COLOR_WINDOW)).unwrap()
            );
            assert_eq!(
                SendMessageW(list, LVM_GETTEXTCOLOR, None, None).0,
                isize::try_from(GetSysColor(COLOR_WINDOWTEXT)).unwrap()
            );
            assert!(
                native_text(GetDlgItem(Some(pair.details.hwnd()), 2801).unwrap())
                    .contains("private theme brush allocation failure")
            );
            assert!(
                pair.details
                    .apply_color_mode(RankingColorMode::Dark)
                    .is_err()
            );
            assert!(pair.ranking.apply_theme().is_err());
            let _ = UpdateWindow(ranking);
            assert_eq!(
                pair.ranking.rendered_palette_for_test(),
                Some((GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT))),
                "GPU frame must commit the native system palette when custom brushes fail",
            );
            let checkbox = GetDlgItem(Some(ranking), 41801).unwrap();
            let dc = GetDC(Some(checkbox));
            assert_ne!(
                SendMessageW(
                    ranking,
                    WM_CTLCOLORBTN,
                    Some(WPARAM(dc.0 as usize)),
                    Some(LPARAM(checkbox.0 as isize))
                )
                .0,
                0
            );
            assert_eq!(GetTextColor(dc).0, GetSysColor(COLOR_WINDOWTEXT));
            assert_eq!(GetBkColor(dc).0, GetSysColor(COLOR_WINDOW));
            ReleaseDC(Some(checkbox), dc);
            // Options and parent dispatch remain operable; saving the request must not claim application.
            SendMessageW(ranking, WM_COMMAND, Some(WPARAM(42400)), None);
            let options =
                FindWindowExW(None, None, w!("TrafficMonitorRs.RankingOptions.v1"), None).unwrap();
            let theme = GetDlgItem(Some(options), 3504).unwrap();
            SendMessageW(theme, CB_SETCURSEL, Some(WPARAM(2)), None);
            SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
            let status = native_text(GetDlgItem(Some(options), 3505).unwrap());
            assert!(
                status.contains("部分进程窗口") || status.contains("some process windows"),
                "{status}"
            );
            assert_eq!(
                pair.preferences.borrow().color_mode,
                RankingColorMode::Light
            );
            assert_eq!(
                ProcessRankingSettings::load(&root).unwrap().color_mode,
                RankingColorMode::Light
            );
            for message in [WM_SETTINGCHANGE, WM_THEMECHANGED] {
                SendMessageW(pair.details.hwnd(), message, None, None);
                SendMessageW(ranking, message, None, None);
            }
            SendMessageW(pair.details.hwnd(), WM_CLOSE, None, None);
            pair.details.show();
            pair.details.refresh();
            assert!(IsWindow(Some(pair.details.hwnd())).as_bool());
            assert!(
                native_text(GetDlgItem(Some(pair.details.hwnd()), 2801).unwrap())
                    .contains("private theme brush allocation failure")
            );
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                isize::try_from(GetSysColor(COLOR_WINDOW)).unwrap()
            );
            SetWindowLongPtrW(parent, GWLP_USERDATA, 0);
            drop(pair);
            DestroyWindow(parent).unwrap();
            drop(controller);
            std::fs::remove_dir_all(root).unwrap();
            return;
        }
        let sample = ProcessSnapshot {
            session_id: 55, sequence: 1, interval_ns: 1_000_000_000, state: CaptureState::Available,
            processes: (0..2).map(|index| ProcessTraffic {
                identity: ProcessIdentity { pid: 900_000 + index, started_at_100ns: Some(u64::from(index) + 1), name: "Very long process name — 进程详情与排行主题验证 — preserves sorting and expansion.exe".into() },
                upload_bytes: 1024, download_bytes: 4096,
            }).collect(),
            ..ProcessSnapshot::idle()
        };
        let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
        model.borrow_mut().update(Some(&sample));
        let ranking_model = Rc::new(RefCell::new(ProcessRanking::default()));
        ranking_model.borrow_mut().observe(Some(&sample));
        let pair = Box::new(Pair {
            details: process_details_window::ProcessDetailsWindow::create(
                parent,
                root.clone(),
                model,
                controller.handle(),
            )
            .unwrap(),
            ranking: process_ranking_window::ProcessRankingWindow::create(
                parent,
                ranking_model,
                Rc::clone(&preferences),
                root.clone(),
            )
            .unwrap(),
            preferences,
        });
        SetWindowLongPtrW(parent, GWLP_USERDATA, (&raw const *pair) as isize);
        let list = GetDlgItem(Some(pair.details.hwnd()), 2800).unwrap();
        assert_eq!(
            SendMessageW(list, LVM_GETBKCOLOR, Some(WPARAM(0)), Some(LPARAM(0))).0,
            0x0020_2020,
            "saved forced dark must also color newly opened details"
        );
        pair.details.show();
        pair.ranking.show();
        if std::env::var_os("TM_SHARED_THEME_PAINT_CHILD").is_some() {
            let preserved = verify_parent_repaint(&pair);
            SetWindowLongPtrW(parent, GWLP_USERDATA, 0);
            drop(pair);
            DestroyWindow(parent).unwrap();
            drop(controller);
            std::fs::remove_dir_all(root).unwrap();
            assert!(
                preserved,
                "legitimate parent repaint must preserve already painted child content"
            );
            return;
        }
        pair.ranking.show_options().unwrap();
        let options =
            FindWindowExW(None, None, w!("TrafficMonitorRs.RankingOptions.v1"), None).unwrap();
        let ranking =
            FindWindowExW(None, None, w!("TrafficMonitorRs.ProcessRanking.v1"), None).unwrap();
        let theme = GetDlgItem(Some(options), 3504).unwrap();
        let mut expand = NMITEMACTIVATE {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: NM_DBLCLK,
            },
            iItem: 0,
            ..Default::default()
        };
        SendMessageW(
            pair.details.hwnd(),
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut expand) as isize)),
        );
        assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 3);
        let mut selection = LVITEMW {
            stateMask: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                LVIS_SELECTED.0 | LVIS_FOCUSED.0,
            ),
            state: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                LVIS_SELECTED.0 | LVIS_FOCUSED.0,
            ),
            ..Default::default()
        };
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(1)),
            Some(LPARAM((&raw mut selection) as isize)),
        );
        let mut sort = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 0,
            ..Default::default()
        };
        SendMessageW(
            pair.details.hwnd(),
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut sort) as isize)),
        );
        let mut font_before =
            [0_u8; std::mem::size_of::<windows::Win32::Graphics::Gdi::LOGFONTW>()];
        let font = SendMessageW(list, WM_GETFONT, None, None);
        assert_ne!(
            windows::Win32::Graphics::Gdi::GetObjectW(
                windows::Win32::Graphics::Gdi::HGDIOBJ(font.0 as *mut _),
                i32::try_from(font_before.len()).unwrap(),
                Some(font_before.as_mut_ptr().cast())
            ),
            0
        );
        for (index, mode) in [
            (2, RankingColorMode::Light),
            (1, RankingColorMode::Dark),
            (0, RankingColorMode::System),
        ] {
            SendMessageW(
                list,
                LVM_SETITEMSTATE,
                Some(WPARAM(1)),
                Some(LPARAM((&raw mut selection) as isize)),
            );
            SendMessageW(theme, CB_SETCURSEL, Some(WPARAM(index)), None);
            SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
            assert_eq!(
                ProcessRankingSettings::load(&root).unwrap().color_mode,
                mode
            );
            let background = if mode.is_dark() {
                0x0020_2020
            } else {
                0x00f9_f9f9
            };
            assert_eq!(
                pair.details.background_for_test().1,
                Some(u32::try_from(background).unwrap()),
                "Options must commit the GPU backdrop without a sampling refresh"
            );
            let text = if mode.is_dark() {
                0x00f0_f0f0
            } else {
                0x001e_1e1e
            };
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                background,
                "Options must update details before returning"
            );
            assert_eq!(
                SendMessageW(list, WM_GETFONT, None, None),
                font,
                "theme changes must preserve the DPI font"
            );
            assert_eq!(
                SendMessageW(list, LVM_GETITEMCOUNT, None, None).0,
                3,
                "theme must retain expanded members"
            );
            assert_ne!(
                SendMessageW(
                    list,
                    LVM_GETITEMSTATE,
                    Some(WPARAM(1)),
                    Some(LPARAM(isize::try_from(LVIS_SELECTED.0).unwrap()))
                )
                .0,
                0,
                "theme must retain native selection"
            );
            let range = GetDlgItem(Some(pair.details.hwnd()), 2809).unwrap();
            SendMessageW(range, CB_SETCURSEL, Some(WPARAM(1)), None);
            SendMessageW(
                pair.details.hwnd(),
                WM_COMMAND,
                Some(WPARAM(
                    HISTORY_RANGE_CONTROL | (usize::try_from(CBN_SELCHANGE).unwrap() << 16),
                )),
                Some(LPARAM(range.0 as isize)),
            );
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                background,
                "history range must retain the applied theme"
            );
            SendMessageW(range, CB_SETCURSEL, Some(WPARAM(0)), None);
            SendMessageW(
                pair.details.hwnd(),
                WM_COMMAND,
                Some(WPARAM(
                    HISTORY_RANGE_CONTROL | (usize::try_from(CBN_SELCHANGE).unwrap() << 16),
                )),
                Some(LPARAM(range.0 as isize)),
            );
            assert_eq!(SendMessageW(list, LVM_GETITEMCOUNT, None, None).0, 3);
            let _ = UpdateWindow(ranking);
            assert_eq!(
                pair.ranking.rendered_palette_for_test(),
                Some((
                    u32::try_from(background).unwrap(),
                    u32::try_from(text).unwrap()
                )),
                "Options must commit a ranking GPU frame without a sampling refresh",
            );
            for id in [2801, 2805, 2807] {
                let control = GetDlgItem(Some(pair.details.hwnd()), id).unwrap();
                let dc = GetDC(Some(control));
                assert_ne!(
                    SendMessageW(
                        pair.details.hwnd(),
                        WM_CTLCOLORSTATIC,
                        Some(WPARAM(dc.0 as usize)),
                        Some(LPARAM(control.0 as isize))
                    )
                    .0,
                    0
                );
                assert_eq!(GetTextColor(dc).0, u32::try_from(text).unwrap());
                assert_eq!(GetBkColor(dc).0, u32::try_from(background).unwrap());
                ReleaseDC(Some(control), dc);
            }
            for message in [WM_SETTINGCHANGE, WM_THEMECHANGED] {
                SendMessageW(pair.details.hwnd(), message, None, None);
                SendMessageW(ranking, message, None, None);
                assert_eq!(
                    SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                    background,
                    "already open details must apply the shared mode immediately"
                );
                assert_eq!(SendMessageW(list, LVM_GETTEXTCOLOR, None, None).0, text);
            }
            SendMessageW(pair.details.hwnd(), WM_CLOSE, None, None);
            pair.details.show();
            SendMessageW(ranking, WM_CLOSE, None, None);
            pair.ranking.show();
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                background,
                "close/show must retain theme"
            );
            let recreated = process_details_window::ProcessDetailsWindow::create(
                parent,
                root.clone(),
                Rc::new(RefCell::new(ProcessDetailsModel::default())),
                controller.handle(),
            )
            .unwrap();
            let restored_list = GetDlgItem(Some(recreated.hwnd()), 2800).unwrap();
            assert_eq!(
                SendMessageW(restored_list, LVM_GETBKCOLOR, None, None).0,
                background,
                "recreated window must use durable theme"
            );
            drop(recreated);
        }
        let source = root.join("legacy-theme.json");
        let imported = root.join("imported");
        std::fs::create_dir_all(&imported).unwrap();
        GeoSettings { enabled: false }.save(&imported).unwrap();
        for (value, mode) in [
            (0, RankingColorMode::System),
            (1, RankingColorMode::Dark),
            (2, RankingColorMode::Light),
        ] {
            let bytes = format!("{{\"color_mode\":{value}}}").into_bytes();
            std::fs::write(&source, &bytes).unwrap();
            let import = ProcessSettingsImport::read(&source).unwrap();
            let report = import
                .commit(&imported, SettingsPolicy::PreserveNative)
                .unwrap();
            assert!(report.contains("shared theme") || report.contains("详情与排行共用主题"));
            assert_eq!(
                ProcessRankingSettings::load(&imported).unwrap().color_mode,
                mode
            );
            let window = process_details_window::ProcessDetailsWindow::create(
                parent,
                imported.clone(),
                Rc::new(RefCell::new(ProcessDetailsModel::default())),
                controller.handle(),
            )
            .unwrap();
            let list = GetDlgItem(Some(window.hwnd()), 2800).unwrap();
            assert_eq!(
                SendMessageW(list, LVM_GETBKCOLOR, None, None).0,
                if mode.is_dark() {
                    0x0020_2020
                } else {
                    0x00f9_f9f9
                }
            );
            drop(window);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
        }
        ProcessRankingSettings {
            color_mode: RankingColorMode::Dark,
            ..ProcessRankingSettings::load(&imported).unwrap()
        }
        .save(&imported)
        .unwrap();
        std::fs::write(&source, b"{\"color_mode\":2}").unwrap();
        let import = ProcessSettingsImport::read(&source).unwrap();
        let report = import
            .commit(&imported, SettingsPolicy::PreserveNative)
            .unwrap();
        assert!(report.contains("保护") || report.contains("Protected"));
        assert_eq!(
            ProcessRankingSettings::load(&imported).unwrap().color_mode,
            RankingColorMode::Dark
        );
        std::fs::write(&source, b"{\"color_mode\":7}").unwrap();
        let report = ProcessSettingsImport::read(&source)
            .unwrap()
            .commit(&imported, SettingsPolicy::ReplaceNative)
            .unwrap();
        assert!(report.contains("未应用") || report.contains("Not applied"));
        assert_eq!(
            ProcessRankingSettings::load(&imported).unwrap().color_mode,
            RankingColorMode::Dark
        );
        let before = std::fs::read(root.join("process-ranking-settings.json")).unwrap();
        let temporary = root.join(format!(
            "process-ranking-settings.{}.tmp",
            std::process::id()
        ));
        std::fs::write(&temporary, b"owned failure fixture").unwrap();
        SendMessageW(theme, CB_SETCURSEL, Some(WPARAM(1)), None);
        SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
        assert_eq!(
            std::fs::read(root.join("process-ranking-settings.json")).unwrap(),
            before,
            "failed save must preserve durable settings"
        );
        assert_eq!(
            pair.preferences.borrow().color_mode,
            RankingColorMode::System
        );
        let status = GetDlgItem(Some(options), 3505).unwrap();
        assert!(!native_text(status).contains("Saved and applied"));
        assert!(!native_text(status).contains("已保存并应用"));
        std::fs::remove_file(temporary).unwrap();
        DestroyWindow(list).unwrap();
        SendMessageW(options, WM_COMMAND, Some(WPARAM(42401)), None);
        assert_eq!(
            ProcessRankingSettings::load(&root).unwrap().color_mode,
            RankingColorMode::Dark,
            "save succeeded even when one native application failed"
        );
        assert!(
            native_text(status).contains("部分进程窗口")
                || native_text(status).contains("some process windows"),
            "must report partial native application: {}",
            native_text(status)
        );
        SetWindowLongPtrW(parent, GWLP_USERDATA, 0);
        drop(pair);
        DestroyWindow(parent).unwrap();
    }
    let details: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("process-details.json")).unwrap()).unwrap();
    assert!(
        details.get("color_mode").is_none(),
        "theme must not create another preference"
    );
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
}

unsafe fn verify_parent_repaint(pair: &Pair) -> bool {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
    };
    // SAFETY: all windows are owned by this child on its non-input desktop. Each view
    // is observed separately; no direct WM_PAINT or child repaint occurs after the parent update.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        assert!(!previous.is_invalid());
        let ranking =
            FindWindowExW(None, None, w!("TrafficMonitorRs.ProcessRanking.v1"), None).unwrap();
        SendMessageW(ranking, WM_CLOSE, None, None);
        let details = pair.details.hwnd();
        // The top status uses composition. Keep this GDI pixel-preservation assertion
        // on the native read-only action EDIT, which still needs the parent's clipping.
        let status = GetDlgItem(Some(details), 2807).unwrap();
        let text: Vec<_> = "Not installed. Basic monitoring remains available; installation requires administrator authorization.\r\nConfirmed identities with traffic remain for this application run; incomplete identities show only the current interval.".encode_utf16().chain(Some(0)).collect();
        SetWindowTextW(status, PCWSTR(text.as_ptr())).unwrap();
        let dpi = i32::try_from(windows::Win32::UI::HiDpi::GetDpiForWindow(details)).unwrap();
        SetWindowPos(
            details,
            None,
            20,
            20,
            720 * dpi / 96,
            640 * dpi / 96,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
        let details_ok = child_survives_parent_repaint(details, status, "Details action EDIT");
        SendMessageW(details, WM_CLOSE, None, None);
        pair.ranking.show();
        SetWindowPos(
            ranking,
            None,
            20,
            20,
            650 * dpi / 96,
            620 * dpi / 96,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
        let close = GetDlgItem(Some(ranking), 41802).unwrap();
        assert_eq!(native_text(close), "Close");
        let ranking_ok = child_survives_parent_repaint(ranking, close, "Ranking Close");
        assert!(!SetThreadDpiAwarenessContext(previous).is_invalid());
        details_ok && ranking_ok
    }
}

unsafe fn child_survives_parent_repaint(parent: HWND, child: HWND, name: &str) -> bool {
    // SAFETY: legitimate synchronous native invalidation first paints all owned children,
    // then requests only the parent's repaint. Sampling reads without drawing or flushing children.
    unsafe {
        assert!(
            RedrawWindow(
                Some(parent),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW
            )
            .as_bool()
        );
        let before = child_pixels(child);
        assert!(
            before.iter().any(|color| *color != before[0]),
            "{name}: initial child content was not painted"
        );
        assert!(
            RedrawWindow(
                Some(parent),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_NOCHILDREN | RDW_UPDATENOW
            )
            .as_bool()
        );
        let after = child_pixels(child);
        let changed = before
            .iter()
            .zip(&after)
            .filter(|(left, right)| left != right)
            .count();
        eprintln!(
            "{name}: parent-only legitimate redraw changed {changed}/{} child pixels",
            before.len()
        );
        changed == 0
    }
}

unsafe fn child_pixels(child: HWND) -> Vec<u32> {
    // SAFETY: the live child owns this DC; release it before assertions. GetPixel reads
    // a bounded left-side region and does not cause another child paint.
    unsafe {
        let mut rect = windows::Win32::Foundation::RECT::default();
        GetClientRect(child, &raw mut rect).unwrap();
        let dc = GetDC(Some(child));
        assert!(!dc.is_invalid());
        let mut pixels = Vec::new();
        for y in 0..rect.bottom {
            for x in 0..rect.right.min(180) {
                pixels.push(GetPixel(dc, x, y).0);
            }
        }
        ReleaseDC(Some(child), dc);
        assert!(
            !pixels.is_empty() && pixels.iter().all(|color| *color != u32::MAX),
            "private child pixels unavailable"
        );
        pixels
    }
}
