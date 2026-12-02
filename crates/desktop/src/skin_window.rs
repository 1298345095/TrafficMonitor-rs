//! Native skin selection and explicit per-skin appearance overrides.
#![allow(
    unsafe_code,
    reason = "modeless controls are owned and accessed on the desktop UI thread"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::path::PathBuf;
use traffic_monitor_rs::file_pickers;
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::skins::{SkinFont, SkinSettings, SkinThemeSettings};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
    UI::WindowsAndMessaging::{
        BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CW_USEDEFAULT, DefWindowProcW, DestroyWindow,
        ES_AUTOHSCROLL, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextLengthW, GetWindowTextW,
        HMENU, IsDialogMessageW, MSG, PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE,
        SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
        WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    },
};
use windows_strings::{PCWSTR, w};
pub const APPLY_SKIN: u16 = 42303;
const PATH: i32 = 3400;
const FONT: i32 = 3401;
const POINTS: i32 = 3402;
const COLORS: i32 = 3403;
const RESULT: i32 = 3404;
const LARGE: i32 = 3405;
const STYLE: i32 = 3406;
const LABELS: i32 = 3407;
const AUTO_THEME: i32 = 3408;
const DARK_PATH: i32 = 3409;
const LIGHT_PATH: i32 = 3410;
const BROWSE_PATH: u16 = 3411;
const BROWSE_DARK: u16 = 3412;
const BROWSE_LIGHT: u16 = 3413;
pub struct SkinWindow {
    hwnd: HWND,
    baseline: std::cell::RefCell<SkinSettings>,
}
impl SkinWindow {
    pub fn create(parent: HWND) -> windows_result::Result<Self> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.SkinSettings.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: static callback and class name outlive all windows; the parent owns this modeless view.
        unsafe {
            RegisterClassW(&raw const class);
            let hwnd = create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_skin")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                680,
                Some(parent),
                None,
                None,
                None,
            )?;
            let view = Self {
                hwnd,
                baseline: std::cell::RefCell::new(SkinSettings::default()),
            };
            view.control(w!("STATIC"),l10n::text("ui.enter_an_existing_skin_folder_skin_xml_or_skin_ini_with_small_large_png_or_bmp_backgroun"),0,(16,12,710,54),WINDOW_STYLE::default())?;
            view.control(
                w!("EDIT"),
                "",
                PATH,
                (16, 74, 590, 28),
                WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            )?;
            view.control(
                w!("BUTTON"),
                l10n::text("ui.browse"),
                i32::from(BROWSE_PATH),
                (618, 74, 108, 28),
                WS_TABSTOP,
            )?;
            view.control(
                w!("BUTTON"),
                l10n::text("ui.show_more_information_large_layout"),
                LARGE,
                (16, 112, 480, 26),
                WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            )?;
            for (label, id, y) in [
                (l10n::text("ui.skin_font_override"), FONT, 152),
                (l10n::text("ui.font_size_override_pt"), POINTS, 190),
                (l10n::text("ui.skin_font_style"), STYLE, 228),
                (l10n::text("ui.skin_color_overrides"), COLORS, 266),
                (l10n::text("ui.skin_label_overrides"), LABELS, 304),
            ] {
                view.control(
                    w!("STATIC"),
                    label,
                    0,
                    (16, y, 430, 28),
                    WINDOW_STYLE::default(),
                )?;
                view.control(
                    w!("EDIT"),
                    "",
                    id,
                    (448, y, 278, 28),
                    WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                )?;
            }
            view.control(
                w!("BUTTON"),
                l10n::text("ui.apply_and_save"),
                i32::from(APPLY_SKIN),
                (16, 500, 160, 30),
                WS_TABSTOP,
            )?;
            view.control(
                w!("BUTTON"),
                l10n::text("ui.use_default_appearance"),
                i32::from(traffic_monitor_rs::skins::RESET_SKIN),
                (190, 500, 160, 30),
                WS_TABSTOP,
            )?;
            view.control(
                w!("STATIC"),
                l10n::text("ui.no_skin_selected"),
                RESULT,
                (16, 542, 710, 94),
                WINDOW_STYLE::default(),
            )?;
            view.theme_controls()?;
            traffic_monitor_rs::native_ui_font::apply(hwnd)?;
            Ok(view)
        }
    }
    fn theme_controls(&self) -> windows_result::Result<()> {
        // SAFETY: each child is created on its parent's UI thread and owned by that parent.
        unsafe {
            self.control(
                w!("BUTTON"),
                l10n::text("ui.follow_system_light_dark_theme_apply_the_current_theme_immediately"),
                AUTO_THEME,
                (16, 346, 690, 26),
                WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            )?;
            for (label, id, browse, y) in [
                (
                    l10n::text("ui.dark_theme_skin_folder"),
                    DARK_PATH,
                    BROWSE_DARK,
                    380,
                ),
                (
                    l10n::text("ui.light_theme_skin_folder"),
                    LIGHT_PATH,
                    BROWSE_LIGHT,
                    418,
                ),
            ] {
                self.control(
                    w!("STATIC"),
                    label,
                    0,
                    (16, y, 180, 28),
                    WINDOW_STYLE::default(),
                )?;
                self.control(
                    w!("EDIT"),
                    "",
                    id,
                    (200, y, 406, 28),
                    WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                )?;
                self.control(
                    w!("BUTTON"),
                    l10n::text("ui.browse"),
                    i32::from(browse),
                    (618, y, 108, 28),
                    WS_TABSTOP,
                )?;
            }
            self.control(
                w!("STATIC"),
                l10n::text("ui.the_folder_above_is_the_manual_choice_turning_off_automatic_adaptation_restores_it_theme"),
                0,
                (16, 458, 710, 30),
                WINDOW_STYLE::default(),
            )?;
            Ok(())
        }
    }
    unsafe fn control(
        &self,
        class: PCWSTR,
        text: &str,
        id: i32,
        r: (i32, i32, i32, i32),
        style: WINDOW_STYLE,
    ) -> windows_result::Result<()> {
        let text = wide(text);
        // SAFETY: strings are copied synchronously and the parent destroys child controls.
        unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR(text.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                r.0,
                r.1,
                r.2,
                r.3,
                Some(self.hwnd),
                Some(HMENU(usize::try_from(id).expect("control ID") as *mut _)),
                None,
                None,
            )?;
        }
        Ok(())
    }
    pub fn show(&self, settings: &SkinSettings) {
        self.baseline.replace(settings.clone());
        self.set(
            PATH,
            &settings
                .directory
                .as_ref()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        );
        self.set(FONT, settings.font.as_ref().map_or("", |f| f.name.as_str()));
        self.set(
            POINTS,
            &settings
                .font
                .as_ref()
                .map_or_else(String::new, |f| f.points.to_string()),
        );
        self.set(
            STYLE,
            &settings
                .font
                .as_ref()
                .map_or_else(String::new, |f| f.style.to_string()),
        );
        self.set(
            COLORS,
            &settings.colors.map_or_else(String::new, |colors| {
                colors.map(|v| v.to_string()).join(",")
            }),
        );
        self.set(
            LABELS,
            &settings
                .labels
                .as_ref()
                .map_or_else(String::new, |v| v.join("|")),
        );
        // SAFETY: live child controls and owned window are used synchronously on this thread.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), LARGE) {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(settings.large))),
                    None,
                );
            }
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn candidate(&self) -> Result<SkinSettings, String> {
        let path = self.get(PATH);
        let name = self.get(FONT);
        let points = self.get(POINTS);
        let style = self.get(STYLE);
        let font = if name.is_empty() && points.is_empty() && style.is_empty() {
            None
        } else {
            Some(SkinFont {
                name: if name.is_empty() {
                    "微软雅黑".into()
                } else {
                    name
                },
                points: if points.is_empty() {
                    10
                } else {
                    points
                        .parse()
                        .map_err(|_| l10n::text("ui.font_size_must_be_an_integer"))?
                },
                style: if style.is_empty() {
                    0
                } else {
                    style
                        .parse()
                        .map_err(|_| l10n::text("ui.style_must_be_from_0_to_15"))?
                },
            })
        };
        let colors = self.get(COLORS);
        let colors = if colors.trim().is_empty() {
            None
        } else {
            let values: Vec<u32> = colors
                .split(',')
                .map(|s| {
                    s.trim()
                        .parse()
                        .map_err(|_| l10n::text("ui.enter_four_comma_separated_color_integers"))
                })
                .collect::<Result<_, _>>()?;
            if values.len() != 4 || values.iter().any(|v| *v > 0x00ff_ffff) {
                return Err(
                    l10n::text("ui.enter_four_colorref_integers_from_0_to_16777215").into(),
                );
            }
            Some(values.try_into().expect("four colors"))
        };
        let labels = self.get(LABELS);
        let labels = if labels.is_empty() {
            None
        } else {
            Some(
                labels
                    .split('|')
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
                    .try_into()
                    .map_err(|_| l10n::text("ui.enter_four_labels_separated_by"))?,
            )
        };
        // SAFETY: reading one live checkbox owned by this modeless window.
        let large = unsafe {
            GetDlgItem(Some(self.hwnd), LARGE)
                .is_ok_and(|c| SendMessageW(c, BM_GETCHECK, None, None).0 == 1)
        };
        let mut settings = self.baseline.borrow().clone();
        settings.font = font;
        settings.colors = colors;
        settings.labels = labels;
        settings
            .select_directory((!path.trim().is_empty()).then(|| PathBuf::from(path.trim())))
            .map_err(|error| error.to_string())?;
        settings.large = large;
        Ok(settings)
    }
    pub fn set_theme(&self, settings: &SkinThemeSettings) {
        self.set(
            DARK_PATH,
            &settings
                .dark_directory
                .as_ref()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        );
        self.set(
            LIGHT_PATH,
            &settings
                .light_directory
                .as_ref()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        );
        // SAFETY: this UI-thread-owned checkbox copies the check state synchronously.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), AUTO_THEME) {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(settings.auto_adapt))),
                    None,
                );
            }
        }
    }
    pub fn theme_candidate(&self) -> SkinThemeSettings {
        let path = |id| {
            let value = self.get(id);
            (!value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
        };
        // SAFETY: this UI-thread-owned checkbox is read synchronously.
        let auto_adapt = unsafe {
            GetDlgItem(Some(self.hwnd), AUTO_THEME)
                .is_ok_and(|c| SendMessageW(c, BM_GETCHECK, None, None).0 == 1)
        };
        SkinThemeSettings {
            auto_adapt,
            dark_directory: path(DARK_PATH),
            light_directory: path(LIGHT_PATH),
        }
    }
    fn get(&self, id: i32) -> String {
        // SAFETY: native call fills the exact-sized live UTF-16 buffer.
        unsafe {
            let Ok(control) = GetDlgItem(Some(self.hwnd), id) else {
                return String::new();
            };
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(control)).unwrap_or(0) + 1];
            let length = GetWindowTextW(control, &mut text);
            String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
        }
    }
    fn set(&self, id: i32, text: &str) {
        let text = wide(text); // SAFETY: control copies UTF-16 text before this buffer is released.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), id) {
                let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
            }
        }
    }
    pub fn result(&self, text: &str) {
        self.set(RESULT, text);
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: modeless HWND and message are local to the UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for SkinWindow {
    fn drop(&mut self) {
        // SAFETY: unique UI-thread owner destroys the native view.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: native dispatcher arguments are forwarded unchanged, commands copy only integer IDs.
    unsafe {
        if message == WM_CLOSE {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return LRESULT(0);
        }
        if message == WM_COMMAND {
            let command = wp.0 & 0xffff;
            let source = if command == usize::from(BROWSE_PATH) {
                Some(PATH)
            } else if command == usize::from(BROWSE_DARK) {
                Some(DARK_PATH)
            } else if command == usize::from(BROWSE_LIGHT) {
                Some(LIGHT_PATH)
            } else {
                None
            };
            if let Some(source) = source {
                file_pickers::browse_native(hwnd, source, RESULT, |owner| {
                    file_pickers::skin().show_for_hwnd(owner)
                });
                return LRESULT(0);
            }
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(parent), message, wp, lp);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
