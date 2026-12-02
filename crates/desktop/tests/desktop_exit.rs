#![allow(unsafe_code, reason = "native fixture on a private invisible desktop")]

#[allow(
    dead_code,
    reason = "production entry point and error dialog are not used by this runner"
)]
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/geolocation_settings_window.rs"]
mod geolocation_settings_window;
#[path = "../src/help_window.rs"]
mod help_window;
#[path = "../src/history_import_window.rs"]
mod history_import_window;
#[path = "../src/history_window.rs"]
mod history_window;
#[path = "../src/host_settings_window.rs"]
mod host_settings_window;
#[path = "../src/language_window.rs"]
mod language_window;
#[path = "../src/login_window.rs"]
mod login_window;
#[path = "../src/network_details_window.rs"]
mod network_details_window;
#[path = "../src/notification_window.rs"]
mod notification_window;
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[path = "../src/process_import_window.rs"]
mod process_import_window;
#[path = "../src/process_ranking_window.rs"]
mod process_ranking_window;
#[path = "../src/service_panel.rs"]
mod service_panel;
#[path = "../src/settings_controls.rs"]
mod settings_controls;
#[path = "../src/shortcut_window.rs"]
mod shortcut_window;
#[path = "../src/skin_window.rs"]
mod skin_window;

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
static REENTER_TASKBAR_CREATED: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_REENTERED: AtomicBool = AtomicBool::new(false);

static DETAILS_PREVIOUS: [std::sync::atomic::AtomicIsize; 3] =
    [const { std::sync::atomic::AtomicIsize::new(0) }; 3];
static DETAILS_MESSAGES: [std::sync::atomic::AtomicUsize; 8] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; 8];

unsafe extern "system" fn details_refresh_probe(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: the fixture replaces only its own three private process HWND procedures.
    // Original procedures are stored before installing this callback and restored before exit.
    unsafe {
        let role = match GetDlgCtrlID(hwnd) {
            2800 => 0,
            2807 => 2,
            _ => 1,
        };
        let index = match (role, message) {
            (0, windows::Win32::UI::Controls::LVM_SETITEMCOUNT) => Some(0),
            (0, WM_ERASEBKGND) => Some(1),
            (0, WM_PAINT) => Some(2),
            (1, WM_ERASEBKGND) => Some(3),
            (1, WM_PAINT) => Some(4),
            (2, WM_SETTEXT) => Some(5),
            (2, WM_ERASEBKGND) => Some(6),
            (2, WM_PAINT) => Some(7),
            _ => None,
        };
        if let Some(index) = index {
            DETAILS_MESSAGES[index].fetch_add(1, Ordering::SeqCst);
        }
        if role == 1 && message == WM_APP + 49 {
            let status = GetDlgItem(Some(hwnd), 2807).unwrap();
            let text = PCWSTR(lp.0 as *const u16).to_string().unwrap();
            process_details_window::metric_label::update(status, &text).unwrap();
            windows::Win32::Graphics::Gdi::UpdateWindow(status)
                .ok()
                .unwrap();
            return LRESULT(0);
        }
        CallWindowProcW(
            std::mem::transmute::<isize, WNDPROC>(DETAILS_PREVIOUS[role].load(Ordering::SeqCst)),
            hwnd,
            message,
            wp,
            lp,
        )
    }
}

#[test]
fn full_controller_details_refresh_preserves_unchanged_live_and_history_frames() {
    run_exit_scenario(false, false, false, false, false, true);
}

#[test]
fn native_service_panel_covers_previous_background_pixels() {
    run_exit_scenario(false, false, false, false, false, true);
}

#[test]
fn native_dialog_text_avoids_bitmap_dpi_scaling() {
    run_exit_scenario(false, false, false, false, false, true);
}

#[test]
fn native_options_pages_preserve_unsaved_values_and_short_menus() {
    run_exit_scenario(false, false, false, false, false, true);
}

#[test]
fn all_dialogs_have_fonts_backgrounds_and_observation_only_opening() {
    run_exit_scenario(false, false, false, false, false, true);
}

enum NativeProbe {
    Background,
    Dpi,
    Options,
    AllDialogs,
}

#[allow(
    clippy::too_many_lines,
    reason = "complete native-dialog inventory in one controller lifetime"
)]
unsafe fn probe_all_dialogs(controller: HWND, root: &std::path::Path) {
    use windows::Win32::{Graphics::Gdi::*, UI::HiDpi::*};
    const SETTINGS: &[&str] = &[
        "display-settings.json",
        "login-settings.json",
        "host-settings-import.json",
        "process-import-settings.json",
        "process-ranking-settings.json",
        "process-details.json",
        "process-refresh.json",
        "history-view.json",
        "language-settings.json",
        "floating-settings.json",
        "skin-settings.json",
        "skin-theme-settings.json",
        "tray-settings.json",
        "taskbar-appearance.json",
        "geolocation-settings.json",
        "notifications.json",
        "updates.json",
        "floating-shortcut.json",
        "taskbar-shortcut.json",
    ];
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        // SAFETY: synchronous enumeration borrows this vector only until returning.
        unsafe {
            (*(data.0 as *mut Vec<HWND>)).push(hwnd);
        }
        windows::core::BOOL(1)
    }
    let settings = || {
        SETTINGS
            .iter()
            .map(|name| (*name, fs::read(root.join(name)).ok()))
            .collect::<Vec<_>>()
    };
    // SAFETY: the driver addresses only the complete controller on its private desktop. Painting
    // targets an owned offscreen bitmap, and no command applies settings or starts collection.
    unsafe {
        let before = settings();
        let context = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut failures = Vec::new();
        let mut total = 0;
        for (command, class, buffered) in [
            (40001, "TrafficMonitorRs.Desktop.v1", false),
            (40600, "TrafficMonitorRs.NetworkDetails.v1", false),
            (40500, "TrafficMonitorRs.History.v1", false),
            (40300, "TrafficMonitorRs.Service.v1", false),
            (41700, "TrafficMonitorRs.ProcessDetails.v1", false),
            (41800, "TrafficMonitorRs.ProcessRanking.v1", true),
            (42400, "TrafficMonitorRs.RankingOptions.v1", false),
            (42100, "TrafficMonitorRs.Login.v1", false),
            (40920, "TrafficMonitorRs.Language.v1", false),
            (40900, "TrafficMonitorRs.Notifications.v1", false),
            (40100, "TrafficMonitorRs.Help.v1", false),
            (40700, "TrafficMonitorRs.HistoryImport.v1", false),
            (41100, "TrafficMonitorRs.HostSettingsImport.v1", false),
            (42800, "TrafficMonitorRs.ProcessImport.v1", false),
            (42600, "TrafficMonitorRs.GeoDatabaseSettings.v1", false),
            (42700, "TrafficMonitorRs.TaskbarAppearance.v1", false),
            (45100, "TrafficMonitorRs.HostShortcuts.v1", false),
            (
                traffic_monitor_rs::skins::CHOOSE_SKIN,
                "TrafficMonitorRs.SkinSettings.v1",
                false,
            ),
        ] {
            let before_open = settings();
            SendMessageW(controller, WM_COMMAND, Some(WPARAM(command as usize)), None);
            let after_open = settings();
            if before_open != after_open {
                failures.push(format!("{class} saved settings just by opening"));
            }
            let class_wide: Vec<_> = class.encode_utf16().chain(Some(0)).collect();
            let window = FindWindowW(PCWSTR(class_wide.as_ptr()), None).unwrap();
            let mut expected_font = NONCLIENTMETRICSW {
                cbSize: u32::try_from(std::mem::size_of::<NONCLIENTMETRICSW>()).unwrap(),
                ..Default::default()
            };
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                expected_font.cbSize,
                Some((&raw mut expected_font).cast()),
                0,
                GetDpiForWindow(window),
            )
            .unwrap();
            let mut children = Vec::<HWND>::new();
            let _ = EnumChildWindows(
                Some(window),
                Some(collect),
                LPARAM((&raw mut children) as isize),
            );
            for child in children {
                let mut name = [0; 64];
                let length = usize::try_from(GetClassNameW(child, &mut name)).unwrap();
                let name = String::from_utf16_lossy(&name[..length]);
                if name.eq_ignore_ascii_case("STATIC") {
                    if !traffic_monitor_rs::native_status::is_installed(child) {
                        failures.push(format!(
                            "{class} control {} retained GDI label painting",
                            GetDlgCtrlID(child)
                        ));
                    }
                } else if name.eq_ignore_ascii_case("EDIT")
                    && traffic_monitor_rs::native_status::is_installed(child)
                {
                    failures.push(format!(
                        "{class} EDIT {} lost its native editing behavior",
                        GetDlgCtrlID(child)
                    ));
                }
                if [
                    "Static",
                    "Edit",
                    "Button",
                    "ComboBox",
                    "SysListView32",
                    "SysMonthCal32",
                    "SysTabControl32",
                ]
                .iter()
                .any(|known| name.eq_ignore_ascii_case(known))
                {
                    let (font, pitch) = native_font_info(child);
                    total += 1;
                    if font == 0 || pitch.0 & 4 == 0 {
                        failures.push(format!(
                            "{class} control {} has a bitmap/missing font",
                            GetDlgCtrlID(child)
                        ));
                    }
                    let mut actual = LOGFONTW::default();
                    GetObjectW(
                        HGDIOBJ(font as *mut _),
                        i32::try_from(std::mem::size_of::<LOGFONTW>()).unwrap(),
                        Some((&raw mut actual).cast()),
                    );
                    let expected = expected_font.lfMessageFont;
                    if actual.lfFaceName != expected.lfFaceName
                        || actual.lfHeight != expected.lfHeight
                        || actual.lfWeight != expected.lfWeight
                    {
                        failures.push(format!(
                            "{class} control {} uses a separate dialog font",
                            GetDlgCtrlID(child)
                        ));
                    }
                }
            }
            if !buffered {
                let dc = CreateCompatibleDC(None);
                let screen = GetDC(None);
                let bitmap = CreateCompatibleBitmap(screen, 8, 8);
                ReleaseDC(None, screen);
                let old = SelectObject(dc, bitmap.into());
                let seed = windows::Win32::Foundation::COLORREF(0x00e1_27b3);
                SetPixel(dc, 1, 1, seed);
                SendMessageW(window, WM_ERASEBKGND, Some(WPARAM(dc.0 as usize)), None);
                let retained = GetPixel(dc, 1, 1) == seed;
                if class == "TrafficMonitorRs.ProcessDetails.v1" && !retained {
                    failures.push(format!(
                        "{class} GPU background unexpectedly painted the supplied HDC"
                    ));
                } else if class != "TrafficMonitorRs.ProcessDetails.v1" && retained {
                    failures.push(format!("{class} retained pixels behind its background"));
                }
                SelectObject(dc, old);
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
            }
            eprintln!("DIALOG AUDIT {class}");
            if window != controller {
                SendMessageW(window, WM_CLOSE, None, None);
            }
        }
        SetThreadDpiAwarenessContext(context);
        let after = settings();
        let changed: Vec<_> = before
            .iter()
            .zip(&after)
            .filter(|(old, now)| old != now)
            .map(|(old, _)| old.0)
            .collect();
        eprintln!("DIALOG AUDIT controls={total} failures={failures:?} saved_on_open={changed:?}");
        assert!(total > 100);
        assert!(
            failures.is_empty(),
            "native dialog audit failed: {failures:?}"
        );
        assert!(
            changed.iter().all(|name| *name == "process-details.json"),
            "observation changed preferences other than the details window's close-time geometry: {changed:?}"
        );
    }
}

unsafe fn select_options_page(controller: HWND, page: usize) {
    use windows::Win32::UI::Controls::{NMHDR, TCM_SETCURSEL, TCN_SELCHANGE};
    // SAFETY: fixture drives only its private root and the native tab notification contract.
    unsafe {
        let tab = GetDlgItem(Some(controller), 45500).unwrap();
        SendMessageW(tab, TCM_SETCURSEL, Some(WPARAM(page)), None);
        let header = NMHDR {
            hwndFrom: tab,
            idFrom: 45500,
            code: TCN_SELCHANGE,
        };
        SendMessageW(
            controller,
            WM_NOTIFY,
            Some(WPARAM(45500)),
            Some(LPARAM((&raw const header) as isize)),
        );
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one user journey on the complete private controller"
)]
unsafe fn probe_options(controller: HWND, data_root: &std::path::Path) {
    use windows::Win32::{
        Foundation::RECT,
        UI::{Controls::*, HiDpi::*},
    };
    // SAFETY: all handles belong to this private desktop; only UI navigation/value reads are used.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let tab = GetDlgItem(Some(controller), 45500).unwrap();
        assert_eq!(SendMessageW(tab, TCM_GETITEMCOUNT, None, None).0, 4);
        let settings_path = data_root.join("display-settings.json");
        let before_settings = fs::read(&settings_path).ok();
        let refresh = GetDlgItem(Some(controller), 1506).unwrap();
        SetWindowTextW(refresh, w!("750")).unwrap();
        for (page, shown, hidden) in [
            (0, 1201, 3501),
            (1, 3501, 2601),
            (2, 2601, 41700),
            (3, 41700, 1201),
        ] {
            select_options_page(controller, page);
            assert!(IsWindowVisible(GetDlgItem(Some(controller), shown).unwrap()).as_bool());
            assert!(!IsWindowVisible(GetDlgItem(Some(controller), hidden).unwrap()).as_bool());
            for id in [40400, 45501, 1507] {
                assert!(IsWindowVisible(GetDlgItem(Some(controller), id).unwrap()).as_bool());
            }
            let mut client = RECT::default();
            GetClientRect(controller, &raw mut client).unwrap();
            let mut button = RECT::default();
            GetWindowRect(
                GetDlgItem(Some(controller), 45501).unwrap(),
                &raw mut button,
            )
            .unwrap();
            assert!(button.bottom - button.top > 20);
            capture_options_page(controller, page, client.right, client.bottom);
            if page == 0 {
                let mut reading = RECT::default();
                GetWindowRect(
                    GetDlgItem(Some(controller), 1201).unwrap(),
                    &raw mut reading,
                )
                .unwrap();
                let mut point = [windows::Win32::Foundation::POINT {
                    x: reading.left,
                    y: reading.top,
                }];
                windows::Win32::Graphics::Gdi::MapWindowPoints(None, Some(controller), &mut point);
                let dpi = GetDpiForWindow(controller);
                assert_eq!(
                    point[0].x,
                    i32::try_from(32 * dpi / 96).unwrap(),
                    "relayout was scaled twice by the caller DPI context"
                );
                assert!(
                    reading.right - reading.left <= client.right,
                    "monitoring preview extends beyond its options page"
                );
            }
        }
        let mut value = [0u16; 32];
        let length = GetWindowTextW(refresh, &mut value);
        assert_eq!(
            String::from_utf16_lossy(&value[..usize::try_from(length).unwrap()]),
            "750"
        );
        assert_eq!(
            fs::read(&settings_path).ok(),
            before_settings,
            "switching pages saved edits implicitly"
        );
        SendMessageW(
            GetDlgItem(Some(controller), 40400).unwrap(),
            BM_CLICK,
            None,
            None,
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&settings_path).unwrap()).unwrap();
        assert_eq!(
            saved["refresh_ms"], 750,
            "shared footer failed to save the hidden taskbar page"
        );
        select_options_page(controller, 0);
        let checkbox = GetDlgItem(
            Some(controller),
            i32::from(traffic_monitor_rs::floating::TOPMOST_FLOATING),
        )
        .unwrap();
        let before = SendMessageW(checkbox, BM_GETCHECK, None, None).0;
        SendMessageW(checkbox, BM_CLICK, None, None);
        let after = SendMessageW(checkbox, BM_GETCHECK, None, None).0;
        assert_ne!(
            before, after,
            "window action did not synchronize its checkbox"
        );
        let (menu, tray) = desktop::create_desktop_menu().unwrap();
        let count = GetMenuItemCount(Some(menu.0));
        assert!(count <= 14, "daily menu remained a flat list: {count}");
        let mut commands = Vec::new();
        collect_menu_commands(menu.0, &mut commands);
        for required in [
            40001,
            40002,
            40300,
            41700,
            45104,
            1004,
            1300,
            traffic_monitor_rs::floating::TOPMOST_FLOATING,
            traffic_monitor_rs::floating::RECOVER_FLOATING,
            traffic_monitor_rs::floating::OPACITY_FLOATING + 3,
            43515,
        ] {
            assert_eq!(
                commands
                    .iter()
                    .filter(|command| **command == required)
                    .count(),
                1,
                "missing/duplicate menu command {required}"
            );
        }
        let command = u32::from(traffic_monitor_rs::floating::TOPMOST_FLOATING);
        assert_ne!(
            CheckMenuItem(menu.0, command, (MF_BYCOMMAND | MF_CHECKED).0),
            u32::MAX
        );
        assert_ne!(
            GetMenuState(menu.0, command, MF_BYCOMMAND) & MF_CHECKED.0,
            0
        );
        let root = menu.0;
        drop(menu);
        assert!(
            !IsMenu(root).as_bool() && !IsMenu(tray).as_bool(),
            "nested menus leaked after root destruction"
        );
        eprintln!(
            "OPTIONS pages=4; unsaved750retained; daily_menu_items={count}; nested_commands={}; native_menus_released=true",
            commands.len()
        );
        SetThreadDpiAwarenessContext(previous);
    }
}

unsafe fn collect_menu_commands(menu: HMENU, commands: &mut Vec<u16>) {
    // SAFETY: these child menus are borrowed from the fixture's live owned root menu.
    unsafe {
        for position in 0..GetMenuItemCount(Some(menu)) {
            let child = GetSubMenu(menu, position);
            if child.is_invalid() {
                if let Ok(id) = u16::try_from(GetMenuItemID(menu, position))
                    && id != 0
                {
                    commands.push(id);
                }
            } else {
                collect_menu_commands(child, commands);
            }
        }
    }
}

unsafe fn capture_options_page(controller: HWND, page: usize, width: i32, height: i32) {
    use windows::Win32::Graphics::Gdi::*;
    let Some(directory) = std::env::var_os("TM_OPTIONS_CAPTURE_DIR") else {
        return;
    };
    // SAFETY: captures only this fixture's own private client pixels; no user desktop is read.
    unsafe {
        RedrawWindow(
            Some(controller),
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        )
        .ok()
        .unwrap();
        let pixels = retained_label_pixels(controller);
        let bytes = u32::try_from(width * height * 4).unwrap();
        let mut bitmap = vec![0u8; 54];
        bitmap[0..2].copy_from_slice(b"BM");
        bitmap[2..6].copy_from_slice(&(54 + bytes).to_le_bytes());
        bitmap[10..14].copy_from_slice(&54u32.to_le_bytes());
        bitmap[14..18].copy_from_slice(&40u32.to_le_bytes());
        bitmap[18..22].copy_from_slice(&width.to_le_bytes());
        bitmap[22..26].copy_from_slice(&(-height).to_le_bytes());
        bitmap[26..28].copy_from_slice(&1u16.to_le_bytes());
        bitmap[28..30].copy_from_slice(&32u16.to_le_bytes());
        for pixel in pixels {
            bitmap.extend_from_slice(&pixel.to_le_bytes());
        }
        let path = std::path::PathBuf::from(directory).join(format!("options-page-{page}.bmp"));
        fs::write(&path, bitmap).unwrap();
        eprintln!("OPTIONS private capture={}", path.display());
    }
}

unsafe fn probe_native_dialog(controller: HWND, dpi: bool) {
    use windows::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::HiDpi::*};
    // SAFETY: only the full controller's private desktop is used; no service action is sent.
    // The offscreen DC/bitmap remain selected until all synchronous painting has completed.
    unsafe {
        SendMessageW(controller, WM_COMMAND, Some(WPARAM(40300)), None);
        let panel = FindWindowW(w!("TrafficMonitorRs.Service.v1"), None).unwrap();
        if dpi {
            SendMessageW(controller, WM_COMMAND, Some(WPARAM(41700)), None);
            let details = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
            let windows = [
                ("controller", controller),
                ("service", panel),
                ("details", details),
            ];
            let mut unaware = Vec::new();
            for (name, window) in windows {
                let context = GetWindowDpiAwarenessContext(window);
                let awareness = GetAwarenessFromDpiAwarenessContext(context);
                eprintln!(
                    "DPI PROBE {name} awareness={} dpi={}",
                    awareness.0,
                    GetDpiForWindow(window)
                );
                if awareness == DPI_AWARENESS_UNAWARE {
                    unaware.push(name);
                }
            }
            assert!(
                unaware.is_empty(),
                "dialogs subject to bitmap DPI stretching: {unaware:?}"
            );
            probe_native_dialog_geometry(panel);
        } else {
            let mut rect = RECT::default();
            GetClientRect(panel, &raw mut rect).unwrap();
            let dc = CreateCompatibleDC(None);
            let screen = GetDC(Some(panel));
            let bitmap = CreateCompatibleBitmap(screen, rect.right, rect.bottom);
            ReleaseDC(Some(panel), screen);
            let previous = SelectObject(dc, bitmap.into());
            let stale = windows::Win32::Foundation::COLORREF(0x00e1_27b3);
            let brush = CreateSolidBrush(stale);
            FillRect(dc, &raw const rect, brush);
            let erased = SendMessageW(panel, WM_ERASEBKGND, Some(WPARAM(dc.0 as usize)), None);
            // A bottom-right blank strip is outside every panel control.
            let pixel = GetPixel(dc, rect.right - 4, rect.bottom - 4);
            eprintln!(
                "SERVICE BACKGROUND erased={} pixel={:x} expected={:x}",
                erased.0,
                pixel.0,
                GetSysColor(COLOR_WINDOW)
            );
            SelectObject(dc, previous);
            DeleteObject(bitmap.into()).ok().unwrap();
            DeleteObject(brush.into()).ok().unwrap();
            DeleteDC(dc).ok().unwrap();
            assert_eq!(
                pixel.0,
                GetSysColor(COLOR_WINDOW),
                "service panel retained previous underlying pixels"
            );
        }
        SendMessageW(panel, WM_CLOSE, None, None);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "DPI transitions and font release share one private-window lifetime"
)]
unsafe fn probe_native_dialog_geometry(panel: HWND) {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::*,
        UI::HiDpi::*,
    };
    // SAFETY: all handles belong to the private controller. The driver temporarily uses physical
    // coordinates, and the synchronous synthetic notifications borrow valid stack rectangles.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let combo = GetDlgItem(Some(panel), 1410).unwrap();
        let dpi = GetDpiForWindow(panel);
        let mut original = RECT::default();
        GetWindowRect(panel, &raw mut original).unwrap();
        for target in [dpi, 192, dpi, 96, 120, 144, dpi] {
            let font = SendMessageW(combo, WM_GETFONT, None, None).0;
            {
                let scale = |value: i32| {
                    i32::try_from(i64::from(value) * i64::from(target) / i64::from(dpi)).unwrap()
                };
                let suggested = RECT {
                    left: original.left,
                    top: original.top,
                    right: original.left + scale(original.right - original.left),
                    bottom: original.top + scale(original.bottom - original.top),
                };
                SendMessageW(
                    panel,
                    WM_DPICHANGED,
                    Some(WPARAM(target as usize | ((target as usize) << 16))),
                    Some(LPARAM((&raw const suggested) as isize)),
                );
            }
            let assigned = SendMessageW(combo, WM_GETFONT, None, None).0;
            let mut description = LOGFONTW::default();
            assert_ne!(
                GetObjectW(
                    HGDIOBJ(assigned as *mut _),
                    i32::try_from(std::mem::size_of::<LOGFONTW>()).unwrap(),
                    Some((&raw mut description).cast())
                ),
                0
            );
            let size = u32::try_from(std::mem::size_of::<NONCLIENTMETRICSW>()).unwrap();
            let mut metrics = NONCLIENTMETRICSW {
                cbSize: size,
                ..Default::default()
            };
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                size,
                Some((&raw mut metrics).cast()),
                0,
                target,
            )
            .unwrap();
            assert_eq!(
                description.lfHeight, metrics.lfMessageFont.lfHeight,
                "message font retained its old DPI"
            );
            let mut rect = RECT::default();
            GetWindowRect(combo, &raw mut rect).unwrap();
            let mut point = [POINT {
                x: rect.left,
                y: rect.top,
            }];
            MapWindowPoints(None, Some(panel), &mut point);
            assert_eq!(
                (point[0].x, point[0].y, rect.right - rect.left),
                (
                    i32::try_from(target * 20 / 96).unwrap(),
                    i32::try_from(target * 300 / 96).unwrap(),
                    i32::try_from(target * 200 / 96).unwrap()
                )
            );
            let mut dropped = RECT::default();
            SendMessageW(
                combo,
                CB_GETDROPPEDCONTROLRECT,
                None,
                Some(LPARAM((&raw mut dropped) as isize)),
            );
            eprintln!(
                "DPI GEOMETRY target={target} font_height={} dropdown_height={}",
                description.lfHeight,
                dropped.bottom - dropped.top
            );
            assert!(
                dropped.bottom - dropped.top > i32::try_from(target).unwrap(),
                "DPI change collapsed the dropdown to its closed height"
            );
            if font != assigned {
                assert_eq!(
                    GetObjectW(
                        HGDIOBJ(font as *mut _),
                        i32::try_from(std::mem::size_of::<LOGFONTW>()).unwrap(),
                        Some((&raw mut description).cast())
                    ),
                    0,
                    "replaced DPI font was leaked"
                );
            }
            GetWindowRect(GetDlgItem(Some(panel), 1411).unwrap(), &raw mut rect).unwrap();
            let expected = i32::try_from((30 * target + 48) / 96).unwrap();
            eprintln!(
                "DPI ROUNDTRIP target={target} save_height={} expected={expected}",
                rect.bottom - rect.top
            );
            assert_eq!(
                rect.bottom - rect.top,
                expected,
                "fractional DPI transitions accumulated rounding drift"
            );
        }
        SetThreadDpiAwarenessContext(previous);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one private full-controller lifetime includes unchanged and changed retained-pixel probes"
)]
unsafe fn probe_full_controller_details(controller: HWND) {
    use windows::Win32::{Graphics::Gdi::UpdateWindow, UI::Controls::*};
    // SAFETY: the caller's full production controller and driver share only their private desktop.
    // SendMessage synchronizes each UI command; pixel reads never request repaint.
    unsafe {
        probe_controller_fonts(controller);
        SendMessageW(controller, WM_COMMAND, Some(WPARAM(41700)), None);
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        // The top status uses composition and cannot be read through a GDI DC.
        // Keep the full-controller native-pixel regression on the read-only action EDIT;
        // native_status tests verify the actual GPU status glyphs separately.
        let status = GetDlgItem(Some(hwnd), 2807).unwrap();
        let controls = [list, hwnd, status];
        for (role, control) in controls.iter().copied().enumerate() {
            DETAILS_PREVIOUS[role]
                .store(GetWindowLongPtrW(control, GWLP_WNDPROC), Ordering::SeqCst);
            SetWindowLongPtrW(
                control,
                GWLP_WNDPROC,
                details_refresh_probe as *const () as isize,
            );
        }
        let range = GetDlgItem(Some(hwnd), 2809).unwrap();
        let mut observations = Vec::new();
        for mode in [0, 5] {
            if mode != 0 {
                SendMessageW(range, CB_SETCURSEL, Some(WPARAM(mode)), None);
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
                    Some(LPARAM(range.0 as isize)),
                );
                wait_until(|| SendMessageW(list, LVM_GETITEMCOUNT, None, None).0 == 1);
                let selected = LVITEMW {
                    stateMask: LVIS_SELECTED,
                    state: LVIS_SELECTED,
                    ..Default::default()
                };
                SendMessageW(
                    list,
                    LVM_SETITEMSTATE,
                    Some(WPARAM(0)),
                    Some(LPARAM((&raw const selected) as isize)),
                );
            }
            thread::sleep(Duration::from_millis(350));
            SetWindowTextW(
                status,
                w!("Native action feedback remains available. 操作反馈正常。"),
            )
            .unwrap();
            for control in controls {
                let _ = UpdateWindow(control);
            }
            let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
            let anchors: Vec<_> = retained_label_pixels(status)
                .into_iter()
                .map(dark)
                .collect();
            let anchor_count = anchors.iter().filter(|&&value| value).count();
            assert!(
                anchor_count > 20,
                "full-controller status requires actual retained glyph pixels"
            );
            for count in &DETAILS_MESSAGES {
                count.store(0, Ordering::SeqCst);
            }
            let start = Instant::now();
            let mut samples = 0;
            let mut missing = 0;
            while start.elapsed() < Duration::from_secs(2) {
                let pixels = retained_label_pixels(status);
                let retained = pixels
                    .iter()
                    .zip(&anchors)
                    .filter(|(pixel, anchor)| **anchor && dark(**pixel))
                    .count();
                samples += 1;
                missing += usize::from(retained < anchor_count / 3);
                thread::sleep(Duration::from_millis(1));
            }
            let counts: Vec<_> = DETAILS_MESSAGES
                .iter()
                .map(|count| count.load(Ordering::SeqCst))
                .collect();
            eprintln!(
                "FULL CONTROLLER mode={mode} native={counts:?} status_samples={samples} missing_glyphs={missing} anchors={anchor_count}"
            );
            observations.push((mode, counts, missing));
        }
        let mut original = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap() + 1];
        let length = usize::try_from(GetWindowTextW(status, &mut original)).unwrap();
        let original = String::from_utf16_lossy(&original[..length]);
        let set_status = |value| {
            let text: Vec<_> = format!("{original} {value}%")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            SendMessageW(
                hwnd,
                WM_APP + 49,
                None,
                Some(LPARAM(text.as_ptr() as isize)),
            );
            let mut current = vec![0; text.len()];
            GetWindowTextW(status, &mut current);
            assert_eq!(
                current, text,
                "changed status must reach its native control"
            );
        };
        let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
        set_status(40);
        let mut anchors: Vec<_> = retained_label_pixels(status)
            .into_iter()
            .map(dark)
            .collect();
        for value in 40..50 {
            set_status(value);
            for (anchor, pixel) in anchors.iter_mut().zip(retained_label_pixels(status)) {
                *anchor &= dark(pixel);
            }
        }
        let anchor_count = anchors.iter().filter(|&&anchor| anchor).count();
        assert!(anchor_count > 20);
        let private =
            windows::Win32::System::StationsAndDesktops::GetThreadDesktop(GetCurrentThreadId())
                .unwrap()
                .0 as usize;
        let status_handle = status.0 as usize;
        let (ready_tx, ready_rx) = mpsc::channel();
        let sampler = thread::spawn(move || {
            SetThreadDesktop(HDESK(private as *mut _)).unwrap();
            ready_tx.send(()).unwrap();
            let start = Instant::now();
            let mut samples = 0;
            let mut missing = 0;
            while start.elapsed() < Duration::from_secs(2) {
                let pixels = retained_label_pixels(HWND(status_handle as *mut _));
                let retained = pixels
                    .iter()
                    .zip(&anchors)
                    .filter(|(pixel, anchor)| **anchor && dark(**pixel))
                    .count();
                samples += 1;
                missing += usize::from(retained < anchor_count / 3);
                thread::yield_now();
            }
            (samples, missing)
        });
        ready_rx.recv().unwrap();
        for value in 0..200 {
            set_status(40 + value % 10);
            thread::sleep(Duration::from_millis(5));
        }
        let (changed_samples, changed_missing) = sampler.join().unwrap();
        eprintln!(
            "FULL CONTROLLER changed status samples={changed_samples} missing_glyphs={changed_missing} anchors={anchor_count}"
        );
        for (role, control) in controls.iter().copied().enumerate() {
            SetWindowLongPtrW(
                control,
                GWLP_WNDPROC,
                DETAILS_PREVIOUS[role].load(Ordering::SeqCst),
            );
        }
        assert!(
            observations.iter().all(
                |(_, counts, missing)| counts.iter().all(|&count| count == 0) && *missing == 0
            ),
            "unchanged full-controller details must preserve its existing frame: {observations:?}"
        );
        assert!(changed_samples >= 100);
        assert_eq!(
            changed_missing, 0,
            "changed details status must retain stable glyph pixels"
        );
    }
}

fn retained_label_pixels(window: HWND) -> Vec<u32> {
    use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};
    // SAFETY: read only the fixture's live private HWND; restore and release temporary GDI objects.
    unsafe {
        let mut client = RECT::default();
        GetClientRect(window, &raw mut client).unwrap();
        let (width, height) = (client.right, client.bottom);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap(),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            None,
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        )
        .unwrap();
        let memory = CreateCompatibleDC(None);
        let source = GetDC(Some(window));
        let previous = SelectObject(memory, bitmap.into());
        BitBlt(memory, 0, 0, width, height, Some(source), 0, 0, SRCCOPY).unwrap();
        GdiFlush().ok().unwrap();
        let pixels = std::slice::from_raw_parts(
            bits.cast::<u32>(),
            usize::try_from(width * height).unwrap(),
        )
        .to_vec();
        SelectObject(memory, previous);
        DeleteObject(bitmap.into()).ok().unwrap();
        DeleteDC(memory).ok().unwrap();
        ReleaseDC(Some(window), source);
        pixels
    }
}

#[test]
fn changing_controller_readings_retain_rendered_label_pixels() {
    thread::spawn(|| {
        use windows::Win32::{Graphics::Gdi::UpdateWindow, System::StationsAndDesktops::{CloseDesktop, GetThreadDesktop}};
        // SAFETY: this fresh worker creates all windows on its own invisible private desktop.
        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<_> = format!("TrafficMonitor.MetricPixels.{}", std::process::id()).encode_utf16().chain(Some(0)).collect();
            let private = CreateDesktopW(PCWSTR(name.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x01ff, None).unwrap();
            SetThreadDesktop(private).unwrap();
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                lpszClassName: w!("TrafficMonitor.MetricPixels.Parent"),
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((windows::Win32::Graphics::Gdi::COLOR_WINDOW.0 + 1) as usize as *mut _),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&raw const class), 0);
            let parent = CreateWindowExW(WINDOW_EX_STYLE::default(), class.lpszClassName, w!(""), WS_POPUP | WS_VISIBLE, 0, 0, 320, 80, None, None, None, None).unwrap();
            let label = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Memory: 40%"), WS_CHILD | WS_VISIBLE, 10, 10, 300, 40, Some(parent), None, None, None).unwrap();
            desktop::metric_label::install(label).unwrap();
            UpdateWindow(parent).ok().unwrap();
            UpdateWindow(label).ok().unwrap();
            let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
            let mut anchors: Vec<_> = retained_label_pixels(label).into_iter().map(dark).collect();
            for value in 40..50 {
                desktop::update_metric_label(label, &format!("Memory: {value}%")).unwrap();
                UpdateWindow(label).ok().unwrap();
                for (anchor, pixel) in anchors.iter_mut().zip(retained_label_pixels(label)) { *anchor &= dark(pixel); }
            }
            let anchor_count = anchors.iter().filter(|&&anchor| anchor).count();
            assert!(anchor_count > 20, "private native STATIC cannot expose a valid stable glyph baseline");
            let desktop_handle = private.0 as usize;
            let label_handle = label.0 as usize;
            let (ready_tx, ready_rx) = mpsc::channel();
            let raster_worker = thread::spawn(move || {
                SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap();
                ready_tx.send(()).unwrap();
                let started = Instant::now();
                let mut samples = 0;
                let mut missing = 0;
                while started.elapsed() < Duration::from_secs(2) {
                    let pixels = retained_label_pixels(HWND(label_handle as *mut _));
                    let retained = pixels.iter().zip(&anchors).filter(|(pixel, anchor)| **anchor && dark(**pixel)).count();
                    samples += 1;
                    missing += usize::from(retained < anchor_count / 3);
                    thread::yield_now();
                }
                (samples, missing)
            });
            ready_rx.recv().unwrap();
            for value in 0..200 {
                desktop::update_metric_label(label, &format!("Memory: {}%", 40 + value % 10)).unwrap();
                UpdateWindow(label).ok().unwrap();
                thread::sleep(Duration::from_millis(5));
            }
            let (samples, missing) = raster_worker.join().unwrap();
            println!("CONTROLLER TEMPORAL samples={samples} missing_glyphs={missing} anchors={anchor_count}");
            DestroyWindow(parent).unwrap();
            SetThreadDesktop(original).unwrap();
            CloseDesktop(private).unwrap();
            assert!(samples >= 100, "insufficient temporal native STATIC coverage");
            assert_eq!(missing, 0, "actual controller label glyphs disappeared during changed readings");
        }
    }).join().unwrap();
}

fn with_native_settings<T>(
    probe: impl FnOnce(HWND, &settings_controls::SettingsControls) -> T,
) -> T {
    unsafe extern "system" fn parent_procedure(
        hwnd: HWND,
        message: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        // SAFETY: native controls supply a borrowed DC for the fixture's fixed light palette.
        unsafe {
            if matches!(message, WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC) {
                use windows::Win32::{Foundation::COLORREF, Graphics::Gdi::*};
                let dc = HDC(wp.0 as *mut _);
                SetBkColor(dc, COLORREF(0x00ff_ffff));
                SetTextColor(dc, COLORREF(0));
                return LRESULT(GetStockObject(WHITE_BRUSH).0 as isize);
            }
            DefWindowProcW(hwnd, message, wp, lp)
        }
    }
    assert!(std::env::var_os("TM_EXIT_CHILD").is_some());
    // SAFETY: this isolated child binds only its fresh test thread to a private desktop.
    // Native EDIT/IME helper windows can retain that desktop until process exit; the child
    // process scopes their lifetime, while the fixture explicitly destroys its owned parent.
    unsafe {
        let name: Vec<_> = format!(
            "TrafficMonitor.SettingsProbe.{}.{}",
            std::process::id(),
            GetCurrentThreadId()
        )
        .encode_utf16()
        .chain(Some(0))
        .collect();
        let private = CreateDesktopW(
            PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x01ff,
            None,
        )
        .unwrap();
        SetThreadDesktop(private).unwrap();
        let class = WNDCLASSW {
            lpfnWndProc: Some(parent_procedure),
            lpszClassName: w!("TrafficMonitor.NativeSettingsProbe"),
            ..Default::default()
        };
        RegisterClassW(&raw const class);
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!(""),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            1100,
            1000,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let controls = settings_controls::SettingsControls::create(
            parent,
            &traffic_monitor_rs::display_settings::DisplaySettings::default(),
            "Settings ready",
        )
        .unwrap();
        let result = probe(parent, &controls);
        drop(controls);
        DestroyWindow(parent).unwrap();
        result
    }
}

fn native_font_info(child: HWND) -> (isize, windows::Win32::Graphics::Gdi::TMPF_FLAGS) {
    use windows::Win32::Graphics::Gdi::*;
    // SAFETY: fixture HWND/font remain live; temporary DC selection is restored before release.
    unsafe {
        let assigned = SendMessageW(child, WM_GETFONT, None, None).0;
        let dc = GetDC(Some(child));
        let previous = if assigned == 0 {
            None
        } else {
            Some(SelectObject(dc, HGDIOBJ(assigned as *mut _)))
        };
        let mut metrics = TEXTMETRICW::default();
        GetTextMetricsW(dc, &raw mut metrics).ok().unwrap();
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
        ReleaseDC(Some(child), dc);
        (assigned, metrics.tmPitchAndFamily)
    }
}

fn probe_controller_fonts(parent: HWND) {
    unsafe extern "system" fn collect(child: HWND, data: LPARAM) -> windows::core::BOOL {
        // SAFETY: EnumChildWindows synchronously borrows the output vector; native queries finish
        // before its exclusive borrow, and fixture controls stay live through this enumeration.
        unsafe {
            let mut class = [0; 64];
            let count = GetClassNameW(child, &mut class);
            let class = String::from_utf16_lossy(&class[..usize::try_from(count).unwrap()]);
            if ["STATIC", "EDIT", "BUTTON", "COMBOBOX"]
                .iter()
                .any(|name| class.eq_ignore_ascii_case(name))
            {
                let (assigned, pitch) = native_font_info(child);
                let id = GetDlgCtrlID(child);
                let output = &mut *(data.0 as *mut Vec<(i32, isize, u8)>);
                output.push((id, assigned, pitch.0));
            }
        }
        windows::core::BOOL(1)
    }
    let mut fonts = Vec::<(i32, isize, u8)>::new();
    // SAFETY: the vector is exclusively borrowed by the synchronous callback until it returns.
    unsafe {
        let _ = EnumChildWindows(
            Some(parent),
            Some(collect),
            LPARAM((&raw mut fonts) as isize),
        );
    }
    let unset: Vec<_> = fonts
        .iter()
        .filter(|(_, font, pitch)| *font == 0 || pitch & 4 == 0)
        .collect();
    eprintln!("CONTROLLER FONTS count={} missing={unset:?}", fonts.len());
    assert!(
        fonts.len() > 20,
        "the complete controller controls were not created"
    );
    assert!(
        unset.is_empty(),
        "late-created controller controls retained bitmap fonts"
    );
    // SAFETY: the driver owns the complete private controller lifetime and queries only live HWNDs.
    unsafe {
        for id in [1001, 1201, 1202, 1204, 1002, 1005] {
            let label = GetDlgItem(Some(parent), id).unwrap();
            assert_eq!(GetParent(label).unwrap(), parent);
            assert!(traffic_monitor_rs::native_status::is_installed(label));
        }
        assert!(
            !traffic_monitor_rs::native_status::is_installed(
                GetDlgItem(Some(parent), 1203).unwrap()
            ),
            "copyable interface description must retain its native EDIT renderer"
        );
        assert_eq!(
            GetWindowLongPtrW(parent, GWL_EXSTYLE)
                & isize::try_from(WS_EX_NOREDIRECTIONBITMAP.0).unwrap(),
            0
        );
        assert_ne!(
            GetWindowLongPtrW(parent, GWL_STYLE) & isize::try_from(WS_CLIPCHILDREN.0).unwrap(),
            0
        );
    }
}

#[test]
fn native_cpu_method_can_be_selected_and_survives_other_settings_edits() {
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        run_hidden_fixture(thread::current().name().unwrap());
        return;
    }
    with_native_settings(|parent, controls| {
        use traffic_monitor_rs::{display_settings::MonitorItem, monitor::CpuUsageMethod};
        assert_eq!(
            controls.read().unwrap().cpu_usage_method(),
            CpuUsageMethod::CpuTime
        );
        // SAFETY: this fixture owns the live CPU selection combo on a private desktop.
        unsafe {
            let combo = GetDlgItem(
                Some(parent),
                i32::from(settings_controls::CPU_USAGE_METHOD_CONTROL),
            )
            .unwrap();
            assert_eq!(SendMessageW(combo, CB_GETCOUNT, None, None).0, 2);
            SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None);
        }
        let selected = controls.read().unwrap();
        assert_eq!(selected.cpu_usage_method(), CpuUsageMethod::Pdh);
        let edited = selected
            .with_items(vec![MonitorItem::Cpu, MonitorItem::Memory])
            .unwrap();
        controls.set_settings(&edited);
        assert_eq!(
            controls.read().unwrap(),
            edited.with_taskbar_target(Some(
                traffic_monitor_rs::taskbar_target::TaskbarTargetPreference::default()
            ))
        );
    });
}

#[test]
fn native_settings_controls_use_outline_ui_fonts() {
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        run_hidden_fixture(thread::current().name().unwrap());
        return;
    }
    let (fonts, owned_font) = with_native_settings(|parent, _| {
        // SAFETY: inspect only the live fixture root and its native font handle.
        let owned_font = unsafe { SendMessageW(parent, WM_GETFONT, None, None).0 };
        for _ in 0..8 {
            traffic_monitor_rs::native_ui_font::apply(parent).unwrap();
            // SAFETY: same live root, updated synchronously on this thread.
            assert_eq!(
                unsafe { SendMessageW(parent, WM_GETFONT, None, None).0 },
                owned_font
            );
        }
        let fonts = [3501, 2602, 3302, 1507].map(|id| {
            // SAFETY: fixture controls and their borrowed fonts stay live for this inspection.
            unsafe {
                let child = GetDlgItem(Some(parent), id).unwrap();
                let (assigned, pitch) = native_font_info(child);
                (id, assigned, pitch)
            }
        });
        (fonts, owned_font)
    });
    println!("SETTINGS FONT PROBE {fonts:?}");
    for (id, assigned, pitch) in fonts {
        assert_ne!(
            assigned, 0,
            "native settings control {id} retained its default bitmap font"
        );
        assert_ne!(
            pitch.0 & 4,
            0,
            "native settings control {id} is using a raster font"
        );
    }
    // SAFETY: the fixture destroyed all child controls and then their font-owning parent.
    let mut description = windows::Win32::Graphics::Gdi::LOGFONTW::default();
    // GetObjectType can report the encoded handle type after deletion; query the actual object.
    let remaining = unsafe {
        windows::Win32::Graphics::Gdi::GetObjectW(
            windows::Win32::Graphics::Gdi::HGDIOBJ(owned_font as *mut _),
            i32::try_from(std::mem::size_of_val(&description)).unwrap(),
            Some((&raw mut description).cast()),
        )
    };
    println!("FONT RELEASE remaining_descriptor_bytes={remaining}");
    assert_eq!(
        remaining, 0,
        "the UI font descriptor remained live after its window was destroyed"
    );
}

#[test]
fn native_settings_refresh_retains_status_glyphs() {
    native_settings_refresh_probe(false);
}

#[test]
fn native_settings_changing_readings_retain_status_glyphs() {
    native_settings_refresh_probe(true);
}

#[allow(
    clippy::too_many_lines,
    reason = "one private fixture retains the real settings refresh and concurrent glyph observer"
)]
fn native_settings_refresh_probe(changing: bool) {
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        run_hidden_fixture(thread::current().name().unwrap());
        return;
    }
    let (samples, missing, anchors) = with_native_settings(move |parent, controls| {
        use windows::Win32::Graphics::Gdi::UpdateWindow;
        let mut gpu = traffic_monitor_rs::monitor::GpuSnapshot {
            percent: traffic_monitor_rs::monitor::Reading::Available(40.0),
            ..Default::default()
        };
        controls.update_gpu(&gpu);
        // SAFETY: the real settings status EDIT and parent belong to this fixture thread.
        unsafe {
            let status = GetDlgItem(Some(parent), 2602).unwrap();
            UpdateWindow(parent).ok().unwrap();
            UpdateWindow(status).ok().unwrap();
            let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
            let mut anchors: Vec<_> = retained_label_pixels(status)
                .into_iter()
                .map(dark)
                .collect();
            if changing {
                for value in 40..50 {
                    gpu.percent = traffic_monitor_rs::monitor::Reading::Available(f64::from(value));
                    controls.update_gpu(&gpu);
                    UpdateWindow(status).ok().unwrap();
                    for (anchor, pixel) in anchors.iter_mut().zip(retained_label_pixels(status)) {
                        *anchor &= dark(pixel);
                    }
                }
            }
            let anchor_count = anchors.iter().filter(|&&anchor| anchor).count();
            assert!(anchor_count > 20, "status EDIT has no valid glyph baseline");
            assert!(
                anchor_count * 3 < anchors.len(),
                "status EDIT lost the fixture's light background"
            );
            let desktop_handle =
                windows::Win32::System::StationsAndDesktops::GetThreadDesktop(GetCurrentThreadId())
                    .unwrap()
                    .0 as usize;
            let status_handle = status.0 as usize;
            let (ready_tx, ready_rx) = mpsc::channel();
            let raster = thread::spawn(move || {
                SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap();
                ready_tx.send(()).unwrap();
                let started = Instant::now();
                let mut samples = 0;
                let mut missing = 0;
                while started.elapsed() < Duration::from_secs(2) {
                    let retained = retained_label_pixels(HWND(status_handle as *mut _))
                        .into_iter()
                        .zip(&anchors)
                        .filter(|(pixel, anchor)| **anchor && dark(*pixel))
                        .count();
                    samples += 1;
                    missing += usize::from(retained < anchor_count / 3);
                    thread::yield_now();
                }
                (samples, missing)
            });
            ready_rx.recv().unwrap();
            for index in 0..200 {
                if changing {
                    gpu.percent =
                        traffic_monitor_rs::monitor::Reading::Available(f64::from(40 + index % 10));
                }
                controls.update_gpu(&gpu);
                UpdateWindow(status).ok().unwrap();
                thread::sleep(Duration::from_millis(5));
            }
            let (samples, missing) = raster.join().unwrap();
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap() + 1];
            let length = GetWindowTextW(status, &mut text);
            assert_eq!(
                String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()]),
                if changing {
                    "当前使用率：49.0%"
                } else {
                    "当前使用率：40.0%"
                }
            );
            (samples, missing, anchor_count)
        }
    });
    println!(
        "SETTINGS TEMPORAL changing={changing} samples={samples} missing_glyphs={missing} anchors={anchors}"
    );
    assert!(
        samples >= 100,
        "insufficient native settings raster samples"
    );
    assert_eq!(
        missing, 0,
        "settings status glyphs disappeared during repeated controller observations"
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private fixture keeps native subclass, visibility and desktop lifetimes together"
)]
fn repeated_controller_metric_text_does_not_repaint_native_labels() {
    thread::spawn(|| {
        use std::cell::Cell;
        use windows::Win32::System::StationsAndDesktops::{CloseDesktop, GetThreadDesktop};
        thread_local! {
            static PREVIOUS: Cell<isize> = const { Cell::new(0) };
            static TEXT_MESSAGES: Cell<usize> = const { Cell::new(0) };
        }
        unsafe extern "system" fn count(
            hwnd: HWND,
            message: u32,
            wp: WPARAM,
            lp: LPARAM,
        ) -> LRESULT {
            if message == WM_SETTEXT {
                TEXT_MESSAGES.with(|messages| messages.set(messages.get() + 1));
            }
            // SAFETY: saved same-thread STATIC procedure remains live for the fixture HWND.
            unsafe {
                CallWindowProcW(
                    std::mem::transmute::<isize, WNDPROC>(PREVIOUS.with(Cell::get)),
                    hwnd,
                    message,
                    wp,
                    lp,
                )
            }
        }
        // SAFETY: this new thread owns only its private desktop windows; input desktop is untouched.
        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<_> = format!("TrafficMonitor.MetricUpdates.{}", std::process::id())
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let private = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            SetThreadDesktop(private).unwrap();
            let label = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("采样中"),
                WS_POPUP,
                0,
                0,
                300,
                40,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            desktop::metric_label::install(label).unwrap();
            PREVIOUS.with(|previous| {
                previous.set(SetWindowLongPtrW(
                    label,
                    GWLP_WNDPROC,
                    count as *const () as isize,
                ));
            });
            desktop::update_metric_label(label, "内存：42%").unwrap();
            for _ in 0..8 {
                desktop::update_metric_label(label, "内存：42%").unwrap();
            }
            assert_eq!(
                TEXT_MESSAGES.with(Cell::get),
                1,
                "identical controller observations must preserve the current native text"
            );
            desktop::update_metric_label(label, "内存：43%").unwrap();
            assert_eq!(
                TEXT_MESSAGES.with(Cell::get),
                2,
                "changed readings still update immediately"
            );
            let mut text = [0; 64];
            let length = GetWindowTextW(label, &mut text);
            assert_eq!(
                String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()]),
                "内存：43%"
            );
            let _ = ShowWindow(label, SW_HIDE);
            desktop::update_metric_label(label, "Memory: 44%").unwrap();
            assert_eq!(
                GetWindowLongPtrW(label, GWL_STYLE) & isize::try_from(WS_VISIBLE.0).unwrap(),
                0,
                "a changed reading must not reveal a hidden control"
            );
            let _ = ShowWindow(label, SW_SHOWNOACTIVATE);
            desktop::update_metric_label(label, "Memory: 45%").unwrap();
            assert!(
                IsWindowVisible(label).as_bool(),
                "changed readings preserve a visible control"
            );
            DestroyWindow(label).unwrap();
            SetThreadDesktop(original).unwrap();
            CloseDesktop(private).unwrap();
        }
    })
    .join()
    .unwrap();
}
struct ExitOnDrop(HWND);
impl Drop for ExitOnDrop {
    fn drop(&mut self) {
        // SAFETY: the private controller receives an exit command even if driver assertions fail.
        unsafe {
            let _ = PostMessageW(Some(self.0), WM_COMMAND, WPARAM(40002), LPARAM(0));
        }
    }
}

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA {
        return LRESULT(isize::from(!REJECT_NOTIFICATION.load(Ordering::SeqCst)));
    }
    let mut class = [0; 32];
    // SAFETY: class names are copied into the bounded local buffer.
    let buttons = message == WM_WINDOWPOSCHANGING
        && unsafe { GetClassNameW(hwnd, &mut class) } > 0
        && String::from_utf16_lossy(&class).trim_end_matches('\0') == "MSTaskSwWClass";
    if buttons && REENTER_TASKBAR_CREATED.swap(false, Ordering::SeqCst) {
        // SAFETY: the armed fixture window and controller exist only on this private desktop.
        // SetWindowPos is waiting for this foreign-thread callback, so SendMessage re-enters
        // the production controller while its taskbar reconciliation is still on the stack.
        unsafe {
            let controller = FindWindowW(w!("TrafficMonitorRs.Desktop.v1"), None).unwrap();
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            TASKBAR_CREATED_REENTERED.store(true, Ordering::SeqCst);
            eprintln!("private native SetWindowPos callback -> production TaskbarCreated");
            SendMessageW(controller, created, None, None);
        }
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
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(&format!("-{}-", std::process::id()))
        })
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect()
}

#[test]
fn menu_exit_succeeds_after_notification_icon_recovers() {
    run_exit_scenario(false, false, false, false, false, false);
}

#[test]
fn tray_submenu_attachment_failure_releases_its_native_menu_resource() {
    use windows::Win32::System::{
        StationsAndDesktops::{CloseDesktop, GetThreadDesktop},
        Threading::{GR_USEROBJECTS, GetCurrentProcess, GetGuiResources},
    };
    // USER counts are process-wide; other native tests must not affect this measurement.
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        run_hidden_fixture(thread::current().name().unwrap());
        return;
    }
    // SAFETY: this fresh test thread owns no HWND. It joins only its own invisible desktop,
    // restores its original desktop, and never registers an icon or displays a popup.
    let (before, after, failed) = unsafe {
        let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.TrayMenu.Test.{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let private = CreateDesktopW(
            PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x01ff,
            None,
        )
        .unwrap();
        SetThreadDesktop(private).unwrap();
        // Initialize USER menu allocation before measuring this call's ownership boundary.
        let warmup = CreatePopupMenu().unwrap();
        DestroyMenu(warmup).unwrap();
        let before = GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS);
        let failed = desktop::create_tray_menu(HMENU::default()).is_err();
        let after = GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS);
        SetThreadDesktop(original).unwrap();
        CloseDesktop(private).unwrap();
        (before, after, failed)
    };
    assert!(
        failed,
        "invalid parent must fail the real AppendMenuW attachment"
    );
    assert_eq!(
        after, before,
        "failed attachment must release the created submenu"
    );
}

#[test]
fn menu_exit_reports_failure_when_the_normal_exit_marker_cannot_be_written() {
    run_exit_scenario(true, false, false, false, false, false);
}

#[test]
fn floating_and_taskbar_commands_preserve_collection_and_tray_recovery() {
    run_exit_scenario(false, true, false, false, false, false);
}

#[test]
fn taskbar_created_during_native_reservation_change_recovers_and_exits() {
    run_exit_scenario(false, false, false, false, true, false);
}

#[allow(
    clippy::too_many_lines,
    reason = "hidden child, inherited stdio and failure capture share one scoped lifetime"
)]
fn run_hidden_fixture(name: &str) {
    use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
    use windows::{
        Win32::{
            Foundation::{
                CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation,
                WAIT_OBJECT_0,
            },
            System::Threading::{
                CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
                PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES, STARTUPINFOW,
                TerminateProcess, WaitForSingleObject,
            },
        },
        core::PWSTR,
    };
    let output_directory = std::env::var_os("TM_HIDDEN_FIXTURE_LOG_DIR")
        .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let output_path = output_directory.join(format!(
        "tm-hidden-child-{}-{}.log",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&output_path)
        .unwrap();
    let input = fs::File::open("NUL").unwrap();
    let output_handle = HANDLE(output.as_raw_handle());
    let input_handle = HANDLE(input.as_raw_handle());
    let executable = std::env::current_exe().unwrap();
    let mut command: Vec<u16> = format!(
        "\"{}\" --exact {name} --nocapture --test-threads=1",
        executable.display()
    )
    .encode_utf16()
    .chain(Some(0))
    .collect();
    let mut variables: Vec<_> = std::env::vars_os()
        .filter(|(key, _)| !key.eq_ignore_ascii_case("TM_EXIT_CHILD"))
        .collect();
    variables.push(("TM_EXIT_CHILD".into(), "1".into()));
    variables.sort_by_key(|(key, _)| key.to_string_lossy().to_lowercase());
    let mut environment = Vec::<u16>::new();
    for (key, value) in variables {
        environment.extend(key.encode_wide());
        environment.push(u16::from(b'='));
        environment.extend(value.encode_wide());
        environment.push(0);
    }
    environment.push(0);
    let startup = STARTUPINFOW {
        cb: u32::try_from(std::mem::size_of::<STARTUPINFOW>()).unwrap(),
        dwFlags: STARTF_USESHOWWINDOW | STARTF_USESTDHANDLES,
        wShowWindow: u16::try_from(SW_HIDE.0).unwrap(),
        hStdInput: input_handle,
        hStdOutput: output_handle,
        hStdError: output_handle,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: buffers live through CreateProcess; only this newly-created fixture is waited/killed.
    unsafe {
        // SAFETY: these owned stdio handles remain live through child exit; STARTUPINFO borrows them.
        SetHandleInformation(input_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).unwrap();
        SetHandleInformation(output_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).unwrap();
        CreateProcessW(
            None,
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            true,
            CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
            Some(environment.as_ptr().cast()),
            None,
            &raw const startup,
            &raw mut process,
        )
        .unwrap();
        SetHandleInformation(input_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS::default()).unwrap();
        SetHandleInformation(
            output_handle,
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAGS::default(),
        )
        .unwrap();
        let wait = WaitForSingleObject(process.hProcess, 30_000);
        if wait != WAIT_OBJECT_0 {
            let _ = TerminateProcess(process.hProcess, 1);
        }
        let mut exit = 1;
        GetExitCodeProcess(process.hProcess, &raw mut exit).unwrap();
        CloseHandle(process.hThread).unwrap();
        CloseHandle(process.hProcess).unwrap();
        drop(output);
        let child_output = fs::read_to_string(&output_path).unwrap();
        assert_eq!(
            wait,
            WAIT_OBJECT_0,
            "hidden fixture timed out; output={}\n{child_output}",
            output_path.display()
        );
        assert_eq!(
            exit,
            0,
            "hidden-start controller fixture failed; output={}\n{child_output}",
            output_path.display()
        );
        if name.starts_with("native_settings_") {
            eprint!("{child_output}");
        }
        fs::remove_file(output_path).unwrap();
    }
}

#[test]
fn successful_import_logs_completed_when_source_and_value_contain_failure_word() {
    run_exit_scenario(false, false, true, false, false, false);
}

#[test]
fn committed_session_message_stops_desktop_after_cancelled_query_kept_it_running() {
    run_exit_scenario(false, false, false, true, false, false);
}

#[test]
fn failed_retained_activation_survives_shutdown_and_applies_on_next_start() {
    use traffic_monitor_rs::{
        floating::FloatingSettingsStore,
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    };
    if std::env::var_os("TM_EXIT_CHILD").is_some() {
        run_exit_scenario(false, false, false, false, false, false);
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-floating-restart-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }
        .save(data.root())
        .unwrap();
    let source = root.join("legacy.ini");
    fs::write(&source,b"[config]\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nshow_task_bar_wnd=false\nposition_x=120\nposition_y=200\n").unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    fs::remove_file(FloatingSettingsStore::new(&root).path()).unwrap();
    let receipt_path = root.join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt.as_object_mut().unwrap().remove("floating_baseline");
    for entry in receipt["entries"].as_array_mut().unwrap() {
        entry["status"] = "未生效：窗口功能待实现".into();
    }
    fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    fs::remove_file(source).unwrap();
    for phase in ["failed", "retry", "choice", "preserve"] {
        if phase == "choice" {
            fs::remove_file(FloatingSettingsStore::new(&root).path()).unwrap();
            fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "failed_retained_activation_survives_shutdown_and_applies_on_next_start",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_EXIT_CHILD", "1")
            .env("TM_FLOATING_RETRY_ROOT", &root)
            .env("TM_FLOATING_RETRY_PHASE", phase)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "phase={phase}\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[allow(
    clippy::too_many_lines,
    reason = "keep native desktop, shell and UI lifetimes together"
)]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "private fixture selects independent UI scenarios"
)]
fn run_exit_scenario(
    fail_exit_marker: bool,
    exercise_floating: bool,
    exercise_import: bool,
    session_ending: bool,
    exercise_reentrant_taskbar: bool,
    exercise_details: bool,
) {
    let rendering_probe = match thread::current().name().unwrap_or("") {
        "native_service_panel_covers_previous_background_pixels" => Some(NativeProbe::Background),
        "native_dialog_text_avoids_bitmap_dpi_scaling" => Some(NativeProbe::Dpi),
        "native_options_pages_preserve_unsaved_values_and_short_menus" => {
            Some(NativeProbe::Options)
        }
        "all_dialogs_have_fonts_backgrounds_and_observation_only_opening" => {
            Some(NativeProbe::AllDialogs)
        }
        _ => None,
    };
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        let current = thread::current();
        if exercise_floating {
            run_hidden_fixture(current.name().unwrap());
            return;
        }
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
        if exercise_details {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
        }
        return;
    }
    let retry_phase = std::env::var("TM_FLOATING_RETRY_PHASE").ok();
    let root = std::env::var_os("TM_FLOATING_RETRY_ROOT").map_or_else(
        || {
            std::env::temp_dir().join(format!(
                "tm-desktop-exit-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
        },
        std::path::PathBuf::from,
    );
    let data = UserData::open_at(&root).unwrap();
    if exercise_details {
        use traffic_monitor_rs::{
            process_history::{HistoryTime, ProcessHistory},
            process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        };
        let mut history = ProcessHistory::open(data.root()).unwrap();
        history
            .observe(
                &ProcessSnapshot {
                    session_id: 900,
                    sequence: 1,
                    interval_ns: 1_000_000_000,
                    state: CaptureState::Available,
                    processes: vec![ProcessTraffic {
                        identity: ProcessIdentity {
                            pid: 42,
                            started_at_100ns: Some(100),
                            name: "worker.exe".into(),
                        },
                        upload_bytes: 120,
                        download_bytes: 240,
                    }],
                    ..ProcessSnapshot::idle()
                },
                HistoryTime::now().unwrap(),
            )
            .unwrap();
    }
    // This existing driver identifies its own confirmation by Chinese caption. Its independent
    // preferences must pin that fixture locale instead of inheriting the machine's System choice.
    traffic_monitor_rs::localization::LanguageStore::new(data.root())
        .save(&traffic_monitor_rs::localization::LanguageSettings::for_language("zh-CN").unwrap())
        .unwrap();
    let receipt_blocker = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }
        .save(data.root())
        .unwrap();
    if matches!(retry_phase.as_deref(), Some("failed" | "choice")) {
        fs::write(&receipt_blocker, b"blocked receipt commit").unwrap();
    }
    let source = root.join("失败来源.ini");
    let source_bytes =
        "\u{feff}[general]\nmonitor_time_span=500\n[config]\nskin_selected=失败皮肤\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nshow_task_bar_wnd=false\n".as_bytes();
    if exercise_import {
        fs::write(&source, source_bytes).unwrap();
        // The value deliberately contains “失败”, but now names a supported, valid INI skin.
        let skin = root.join("skins/失败皮肤");
        fs::create_dir_all(&skin).unwrap();
        for file in ["skin.ini", "background.bmp", "background_l.bmp"] {
            fs::copy(
                std::path::Path::new("tests/fixtures/skins/legacy03").join(file),
                skin.join(file),
            )
            .unwrap();
        }
    }
    let driver_source = source.clone();
    let driver_retry_phase = retry_phase.clone();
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
            if exercise_floating || exercise_import || exercise_reentrant_taskbar {
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
                .unwrap();
                for name in [w!("ReBarWindow32"), w!("MSTaskSwWClass")] {
                    let class = WNDCLASSW {
                        lpfnWndProc: Some(fixture_proc),
                        hInstance: instance,
                        lpszClassName: name,
                        ..Default::default()
                    };
                    RegisterClassW(&raw const class);
                }
                let rebar = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("ReBarWindow32"),
                    w!(""),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1000,
                    60,
                    Some(hwnd),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("MSTaskSwWClass"),
                    w!(""),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1000,
                    60,
                    Some(rebar),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
            }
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
        let _exit = ExitOnDrop(hwnd);
        if exercise_details {
            // SAFETY: only the private full-controller fixture is driven and sampled.
            unsafe {
                match rendering_probe {
                    Some(NativeProbe::Background) => probe_native_dialog(hwnd, false),
                    Some(NativeProbe::Dpi) => probe_native_dialog(hwnd, true),
                    Some(NativeProbe::Options) => probe_options(hwnd, log_root.parent().unwrap()),
                    Some(NativeProbe::AllDialogs) => {
                        probe_all_dialogs(hwnd, log_root.parent().unwrap());
                    }
                    None => probe_full_controller_details(hwnd),
                }
            }
        }
        if exercise_reentrant_taskbar {
            // Keep this aborting regression's verdict bounded: an in-process dump can suspend
            // the fake shell that synchronously waits for the UI. Do not catch either panic.
            std::panic::set_hook(Box::new(|info| eprintln!("{info}")));
            // SAFETY: changes only the private fixture's native taskbar parent. The buttons
            // callback synchronously re-enters production during the reservation adjustment.
            unsafe {
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                REENTER_TASKBAR_CREATED.store(true, Ordering::SeqCst);
                SetWindowPos(
                    rebar,
                    None,
                    0,
                    0,
                    900,
                    60,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
                .unwrap();
                SendMessageW(hwnd, WM_TIMER, Some(WPARAM(2)), None);
                assert!(TASKBAR_CREATED_REENTERED.load(Ordering::SeqCst));
                wait_until(|| log_text(&log_root).contains("operation=tray_recovery "));
                assert!(IsWindow(Some(hwnd)).as_bool());
                let view =
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .unwrap();
                assert!(IsWindowVisible(view).as_bool());
                assert!(
                    FindWindowExW(
                        Some(rebar),
                        Some(view),
                        w!("TrafficMonitorRs.Taskbar.v1"),
                        None
                    )
                    .is_err()
                );
                let buttons = FindWindowExW(Some(rebar), None, w!("MSTaskSwWClass"), None).unwrap();
                let mut parent_rect = windows::Win32::Foundation::RECT::default();
                let mut buttons_rect = windows::Win32::Foundation::RECT::default();
                let mut view_rect = windows::Win32::Foundation::RECT::default();
                GetWindowRect(rebar, &raw mut parent_rect).unwrap();
                GetWindowRect(buttons, &raw mut buttons_rect).unwrap();
                GetWindowRect(view, &raw mut view_rect).unwrap();
                assert_eq!(buttons_rect.right, view_rect.left);
                assert!(view_rect.right <= parent_rect.right);
                eprintln!(
                    "private reentrant taskbar recovery retained one visible, non-overlapping view"
                );
            }
        }
        if let Some(phase) = driver_retry_phase.as_deref() {
            // SAFETY: exercise DPI metadata on this private controller's floating HWND only.
            unsafe {
                let dpi_context = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                    windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                );
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                if matches!(phase, "failed" | "choice") {
                    assert!(log_text(&log_root).contains("operation=activate_retained_floating event=activate_retained_floating result=failed"));
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    GetWindowRect(floating, &raw mut rect).unwrap();
                    SendMessageW(
                        floating,
                        WM_DPICHANGED,
                        Some(WPARAM(144)),
                        Some(LPARAM((&raw const rect) as isize)),
                    );
                    if phase == "choice" {
                        SetWindowPos(
                            floating,
                            None,
                            300,
                            400,
                            0,
                            0,
                            SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
                        )
                        .unwrap();
                        SendMessageW(floating, WM_EXITSIZEMOVE, None, None);
                    }
                } else if phase == "retry" {
                    assert!(!IsWindowVisible(floating).as_bool());
                    assert_ne!(
                        u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                            & WS_EX_TRANSPARENT.0,
                        0
                    );
                } else {
                    wait_until(|| IsWindowVisible(floating).as_bool());
                    assert_eq!(
                        u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                            & WS_EX_TRANSPARENT.0,
                        0
                    );
                }
                windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(dpi_context);
            }
        }
        if exercise_floating {
            use traffic_monitor_rs::floating::*;
            // SAFETY: all handles and commands are on this test's invisible desktop.
            unsafe {
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                let taskbar_present = || {
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .is_ok()
                };
                // Production's 250-ms reconcile tick restores visibility even if STARTUPINFO
                // overrides its first ShowWindow call with SW_HIDE.
                wait_until(|| IsWindowVisible(floating).as_bool());
                assert!(
                    !IsWindowVisible(hwnd).as_bool(),
                    "hidden startup keeps the settings controller hidden"
                );
                assert!(taskbar_present());
                for (offset, expected) in [(0, 255), (1, 204), (2, 153), (3, 102)] {
                    SendMessageW(
                        hwnd,
                        WM_COMMAND,
                        Some(WPARAM(usize::from(OPACITY_FLOATING + offset))),
                        None,
                    );
                    let mut alpha = 0;
                    // Normal-mode opacity belongs to DirectComposition. The dedicated
                    // floating_window fixture covers that renderer; this controller loop
                    // checks current window policy and persistence for each real command.
                    assert!(
                        GetLayeredWindowAttributes(floating, None, Some(&raw mut alpha), None)
                            .is_err()
                    );
                    assert_eq!(
                        GetWindowLongPtrW(floating, GWL_EXSTYLE)
                            & isize::try_from(WS_EX_LAYERED.0).unwrap(),
                        0
                    );
                    let saved = FloatingSettingsStore::new(log_root.parent().unwrap())
                        .load()
                        .unwrap();
                    assert_eq!(saved.alpha(), expected);
                }
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(ALLOW_OUTSIDE_FLOATING))),
                    None,
                );
                assert_eq!(
                    FloatingSettingsStore::new(log_root.parent().unwrap())
                        .load()
                        .unwrap()
                        .allow_outside,
                    Some(true)
                );
                let store = FloatingSettingsStore::new(log_root.parent().unwrap());
                let temporary = store
                    .path()
                    .with_extension(format!("{}.tmp", std::process::id()));
                // The controller runs on another thread in this process; block only its private store.
                fs::write(&temporary, b"blocked preference save").unwrap();
                PostMessageW(
                    Some(hwnd),
                    WM_COMMAND,
                    WPARAM(usize::from(OPACITY_FLOATING + 1)),
                    LPARAM(0),
                )
                .unwrap();
                wait_until(|| FindWindowW(w!("#32770"), None).is_ok());
                let dialog = FindWindowW(w!("#32770"), None).unwrap();
                let mut message = String::new();
                // A dialog HWND is discoverable before its Static children are initialized.
                // Wait for any body text, then keep the exact semantic assertions below.
                wait_until(|| {
                    let mut control = HWND::default();
                    message.clear();
                    while let Ok(next) =
                        FindWindowExW(Some(dialog), Some(control), w!("Static"), None)
                    {
                        control = next;
                        let mut text = [0u16; 2048];
                        let n = GetWindowTextW(control, &mut text);
                        message.push_str(&String::from_utf16_lossy(
                            &text[..usize::try_from(n).unwrap()],
                        ));
                    }
                    !message.is_empty()
                });
                assert!(
                    message.contains("当前悬浮窗已生效，但未能保存到"),
                    "{message}"
                );
                assert!(message.contains("floating-settings.json"));
                assert_eq!(store.load().unwrap().opacity, Some(40));
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(1)), None);
                fs::remove_file(temporary).unwrap();
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(OPACITY_FLOATING + 1))),
                    None,
                );
                assert_eq!(store.load().unwrap().opacity, Some(80));
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(MOUSE_THROUGH_FLOATING))),
                    None,
                );
                assert_ne!(
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                        & WS_EX_TRANSPARENT.0,
                    0
                );
                SendMessageW(floating, WM_CLOSE, None, None);
                wait_until(|| !IsWindowVisible(floating).as_bool());
                assert!(IsWindow(hwnd.into()).as_bool());
                assert!(taskbar_present());
                SendMessageW(hwnd, WM_CLOSE, None, None);
                assert!(!IsWindowVisible(hwnd).as_bool());
                // Existing tray OPEN command always restores settings even while floating is hidden.
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40001)), None);
                assert!(IsWindowVisible(hwnd).as_bool());
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(RECOVER_FLOATING))),
                    None,
                );
                assert!(IsWindowVisible(floating).as_bool());
                assert_eq!(
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                        & WS_EX_TRANSPARENT.0,
                    0
                );
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(SHOW_TASKBAR))),
                    None,
                );
                assert!(!taskbar_present());
                assert!(IsWindowVisible(floating).as_bool());
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(SHOW_TASKBAR))),
                    None,
                );
                assert!(taskbar_present());
                assert!(IsWindowVisible(floating).as_bool());
                let stored = FloatingSettingsStore::new(log_root.parent().unwrap())
                    .load()
                    .unwrap();
                assert!(stored.visible && stored.taskbar_visible && !stored.click_through);
            }
        }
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
            // SAFETY: the exact floating class belongs to this private desktop's controller.
            unsafe {
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                assert!(
                    !IsWindowVisible(floating).as_bool(),
                    "confirmed import hides the current floating view immediately"
                );
                let styles =
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes());
                assert_ne!(styles & WS_EX_TRANSPARENT.0, 0);
                assert_eq!(styles & WS_EX_TOPMOST.0, 0);
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                assert!(
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .is_err(),
                    "confirmed import detaches the prior taskbar view"
                );
            }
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
    if exercise_reentrant_taskbar {
        // SAFETY: the production controller exited, but the private shell still owns these
        // windows until its message loop is stopped below. This never queries the input desktop.
        unsafe {
            let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
            let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
            let buttons = FindWindowExW(Some(rebar), None, w!("MSTaskSwWClass"), None).unwrap();
            assert!(
                FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None).is_err()
            );
            let mut parent_rect = windows::Win32::Foundation::RECT::default();
            let mut buttons_rect = windows::Win32::Foundation::RECT::default();
            GetWindowRect(rebar, &raw mut parent_rect).unwrap();
            GetWindowRect(buttons, &raw mut buttons_rect).unwrap();
            assert_eq!(buttons_rect.right, parent_rect.right);
        }
    }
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
        if exercise_floating {
            assert!(
                result.as_ref().err().is_some_and(|error| error
                    .to_string()
                    .contains("floating_settings: 当前悬浮窗已生效，但未能保存到")),
                "{result:?}\n{log}"
            );
            assert!(
                log.contains("operation=floating_settings event=floating_settings result=failed")
            );
        } else {
            assert!(
                result.is_ok(),
                "Menu Exit after recovery returned {result:?}\n{log}"
            );
        }
        if !exercise_floating {
            assert!(
                fs::read_to_string(root.join("last-desktop-run"))
                    .unwrap()
                    .starts_with("normal ")
            );
        }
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
    if exercise_floating {
        assert!(
            log.contains("operation=run event=run result=failed"),
            "{log}"
        );
    } else {
        assert!(log.contains("operation=normal_exit "), "{log}");
    }
    if retry_phase.as_deref() == Some("failed") {
        assert!(
            !traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
                .path()
                .exists(),
            "DPI and normal shutdown must not persist defaults over a pending retained activation"
        );
        fs::remove_file(receipt_blocker).unwrap();
    } else if retry_phase.as_deref() == Some("retry") {
        let settings = traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
            .load()
            .unwrap();
        assert!(
            !settings.visible
                && settings.locked
                && settings.click_through
                && !settings.taskbar_visible
        );
    } else if matches!(retry_phase.as_deref(), Some("choice" | "preserve")) {
        let settings = traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
            .load()
            .unwrap();
        assert!(
            settings.visible
                && !settings.locked
                && !settings.click_through
                && settings.taskbar_visible
        );
        assert_eq!(settings.position, Some((300, 400)));
        if retry_phase.as_deref() == Some("choice") {
            fs::remove_file(receipt_blocker).unwrap();
        }
    } else {
        fs::remove_dir_all(root).unwrap();
    }
}
