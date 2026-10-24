//! Explicit options remain a normal keyboard-operable window; the hover popup never activates.
use super::{
    APPLY_PROCESS_THEME, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, CREATESTRUCTW, CW_USEDEFAULT, CreateFontW, CreateWindowExW,
    DEFAULT_CHARSET, DefWindowProcW, DestroyWindow, DpiContext, Font, GWLP_USERDATA, GetDlgItem,
    GetDpiForWindow, GetWindowLongPtrW, HMENU, HWND, IsDialogMessageW, IsWindow, LPARAM, LRESULT,
    MSG, OUT_DEFAULT_PRECIS, PCWSTR, PathBuf, ProcessRankingSettings, RankingColorMode, Rc,
    RefCell, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_DPICHANGED, WM_NCCREATE, WM_NCDESTROY, WM_SETFONT, WNDCLASSW, WPARAM,
    WS_CHILD, WS_EX_TOOLWINDOW, WS_TABSTOP, WS_VISIBLE, scale, w,
};
use traffic_monitor_rs::localization as l10n;
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, ES_NUMBER, GetWindowTextW,
    SW_RESTORE, SetForegroundWindow, WS_CAPTION, WS_OVERLAPPED, WS_SYSMENU,
};

pub const OPEN_RANKING_OPTIONS: u16 = 42400;
const APPLY: u16 = 42401;
const CLOSE_OPTIONS: u16 = 42402;
const POPUP: u16 = 3500;
const AREA: u16 = 3501;
const WIDTH: u16 = 3502;
const TIP: u16 = 3503;
const THEME: u16 = 3504;
const STATUS: u16 = 3505;
const TASKBAR_TIP: u16 = 3506;
const FLOATING_TIP: u16 = 3507;
const CLASS: PCWSTR = w!("TrafficMonitorRs.RankingOptions.v1");
const CONTROLS: [(u16, &str, &str, [i32; 4], u32); 12] = [
    (
        POPUP,
        "BUTTON",
        "启用进程悬浮排行（悬停 / 任务栏点击）",
        [20, 20, 560, 28],
        BS_AUTOCHECKBOX as u32,
    ),
    (
        AREA,
        "BUTTON",
        "透明任务栏点击区域",
        [20, 60, 560, 28],
        BS_AUTOCHECKBOX as u32,
    ),
    (
        3510,
        "STATIC",
        "区域宽度（96 DPI 像素，0–500）：",
        [20, 100, 340, 28],
        0,
    ),
    (WIDTH, "EDIT", "100", [365, 100, 120, 28], ES_NUMBER as u32),
    (
        TASKBAR_TIP,
        "BUTTON",
        "显示任务栏原生悬停提示",
        [20, 140, 560, 28],
        BS_AUTOCHECKBOX as u32,
    ),
    (
        FLOATING_TIP,
        "BUTTON",
        "显示主悬浮窗原生悬停提示",
        [20, 180, 560, 28],
        BS_AUTOCHECKBOX as u32,
    ),
    (
        TIP,
        "BUTTON",
        "在主程序原生悬停提示中显示进程网速",
        [20, 220, 560, 28],
        BS_AUTOCHECKBOX as u32,
    ),
    (
        3511,
        "STATIC",
        "进程主题（详情与排行）：",
        [20, 260, 260, 28],
        0,
    ),
    (
        THEME,
        "COMBOBOX",
        "",
        [285, 260, 220, 180],
        CBS_DROPDOWNLIST as u32,
    ),
    (STATUS, "STATIC", "", [20, 306, 560, 50], 0),
    (APPLY, "BUTTON", "应用并保存", [310, 370, 140, 30], 0),
    (CLOSE_OPTIONS, "BUTTON", "关闭", [470, 370, 110, 30], 0),
];
struct OptionsState {
    parent: HWND,
    preferences: Rc<RefCell<ProcessRankingSettings>>,
    root: PathBuf,
    font: RefCell<Font>,
}
pub(super) struct RankingOptionsWindow {
    hwnd: HWND,
    state: Box<OptionsState>,
}
impl RankingOptionsWindow {
    pub(super) fn create(
        parent: HWND,
        preferences: Rc<RefCell<ProcessRankingSettings>>,
        root: PathBuf,
    ) -> windows::core::Result<Self> {
        let _dpi_context = DpiContext::enter()?;
        let state = Box::new(OptionsState {
            parent,
            preferences,
            root,
            font: RefCell::new(make_font(96)?),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(options_proc),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: static class values and stable boxed callback state.
        unsafe {
            RegisterClassW(&raw const class);
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                PCWSTR(
                    l10n::text("TrafficMonitor Rust — 进程排行选项")
                        .encode_utf16()
                        .chain(Some(0))
                        .collect::<Vec<_>>()
                        .as_ptr(),
                ),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                620,
                460,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        for (id, class, title, _, style) in CONTROLS {
            let class: Vec<_> = class.encode_utf16().chain(Some(0)).collect();
            let title = if title.is_empty() {
                title
            } else {
                l10n::text(title)
            };
            let title: Vec<_> = title.encode_utf16().chain(Some(0)).collect();
            // SAFETY: class/text copied synchronously; each ID is local to this owned window.
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    PCWSTR(class.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
                    0,
                    0,
                    0,
                    0,
                    Some(hwnd),
                    Some(HMENU(usize::from(id) as *mut _)),
                    None,
                    None,
                )?;
            }
        }
        let theme = unsafe { GetDlgItem(Some(hwnd), i32::from(THEME))? };
        for title in ["跟随系统", "深色", "浅色"] {
            let title = l10n::text(title)
                .encode_utf16()
                .chain(Some(0))
                .collect::<Vec<_>>();
            unsafe {
                SendMessageW(
                    theme,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(title.as_ptr() as isize)),
                );
            }
        }
        window
            .state
            .layout(hwnd, unsafe { GetDpiForWindow(hwnd) }.max(96))?;
        Ok(window)
    }
    pub(super) fn show(&self) {
        self.state.load_controls(self.hwnd);
        // SAFETY: explicit options request may activate this normal keyboard-operable window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub(super) fn translate_dialog(&self, message: &MSG) -> bool {
        // SAFETY: live same-thread owned HWND and message from its normal message loop.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd).as_bool()
                && IsDialogMessageW(self.hwnd, message).as_bool()
        }
    }
}
impl Drop for RankingOptionsWindow {
    fn drop(&mut self) {
        // SAFETY: destroy controls before dropping callback state/font.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl OptionsState {
    fn layout(&self, hwnd: HWND, dpi: u32) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let font = make_font(dpi)?;
        let mut controls = Vec::new();
        for (id, _, _, [x, y, width, height], _) in CONTROLS {
            // SAFETY: each control is owned; no replacement font is published yet.
            let control = unsafe { GetDlgItem(Some(hwnd), i32::from(id))? };
            unsafe {
                SetWindowPos(
                    control,
                    None,
                    scale(x, dpi),
                    scale(y, dpi),
                    scale(width, dpi),
                    scale(height, dpi),
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )?;
            }
            controls.push(control);
        }
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                scale(620, dpi),
                scale(460, dpi),
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE,
            )?;
        }
        let handle = font.0;
        let previous = self.font.replace(font);
        // SAFETY: both fonts remain owned during every synchronous control update.
        // No fallible operation remains after publishing the replacement.
        for control in controls {
            unsafe {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    Some(WPARAM(handle.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
        }
        drop(previous);
        Ok(())
    }
    fn load_controls(&self, hwnd: HWND) {
        let value = self.preferences.borrow().clone();
        // SAFETY: synchronous scalar/text updates to the options window's owned controls.
        unsafe {
            for (id, checked) in [
                (POPUP, value.popup_enabled),
                (AREA, value.transparent_area),
                (TIP, value.native_tooltip_enabled),
                (TASKBAR_TIP, value.taskbar_tooltip_enabled),
                (FLOATING_TIP, value.floating_tooltip_enabled),
            ] {
                if let Ok(control) = GetDlgItem(Some(hwnd), i32::from(id)) {
                    SendMessageW(
                        control,
                        BM_SETCHECK,
                        Some(WPARAM(usize::from(checked))),
                        None,
                    );
                }
            }
            if let Ok(control) = GetDlgItem(Some(hwnd), i32::from(WIDTH)) {
                let width: Vec<_> = value
                    .transparent_width
                    .to_string()
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                let _ = SetWindowTextW(control, PCWSTR(width.as_ptr()));
            }
            if let Ok(control) = GetDlgItem(Some(hwnd), i32::from(THEME)) {
                SendMessageW(
                    control,
                    CB_SETCURSEL,
                    Some(WPARAM(match value.color_mode {
                        RankingColorMode::System => 0,
                        RankingColorMode::Dark => 1,
                        RankingColorMode::Light => 2,
                    })),
                    None,
                );
            }
        }
    }
    fn save(&self, hwnd: HWND) -> std::io::Result<()> {
        let control =
            |id| unsafe { GetDlgItem(Some(hwnd), i32::from(id)) }.map_err(std::io::Error::other);
        let mut candidate = self.preferences.borrow().clone();
        let mut width = [0_u16; 16];
        // SAFETY: buffer is writable, checkbox/combo queries return scalar values.
        let count = unsafe { GetWindowTextW(control(WIDTH)?, &mut width) };
        candidate.transparent_width =
            String::from_utf16_lossy(&width[..usize::try_from(count).unwrap_or(0)])
                .trim()
                .parse()
                .map_err(|_| std::io::Error::other(l10n::text("透明区域宽度必须为 0–500。")))?;
        unsafe {
            candidate.popup_enabled = SendMessageW(control(POPUP)?, BM_GETCHECK, None, None).0 == 1;
            candidate.transparent_area =
                SendMessageW(control(AREA)?, BM_GETCHECK, None, None).0 == 1;
            candidate.native_tooltip_enabled =
                SendMessageW(control(TIP)?, BM_GETCHECK, None, None).0 == 1;
            candidate.taskbar_tooltip_enabled =
                SendMessageW(control(TASKBAR_TIP)?, BM_GETCHECK, None, None).0 == 1;
            candidate.floating_tooltip_enabled =
                SendMessageW(control(FLOATING_TIP)?, BM_GETCHECK, None, None).0 == 1;
            candidate.color_mode = match SendMessageW(control(THEME)?, CB_GETCURSEL, None, None).0 {
                1 => RankingColorMode::Dark,
                2 => RankingColorMode::Light,
                _ => RankingColorMode::System,
            };
        }
        candidate.save(&self.root)?;
        self.preferences.replace(candidate);
        // SAFETY: desktop owns the same-thread parent. No preferences/options borrow
        // crosses its synchronous callback, which may dispatch child theme messages.
        let failed = unsafe {
            SendMessageW(
                self.parent,
                WM_COMMAND,
                Some(WPARAM(usize::from(APPLY_PROCESS_THEME))),
                None,
            )
        }
        .0 != 0;
        if failed {
            return Err(std::io::Error::other(l10n::text(
                "设置已保存；部分进程窗口主题应用失败，可重开窗口或重试。",
            )));
        }
        Ok(())
    }
}
fn make_font(dpi: u32) -> windows::core::Result<Font> {
    // SAFETY: caller owns this font and releases it only after controls stop using it.
    let font = Font(unsafe {
        CreateFontW(
            -scale(13, dpi),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    });
    if font.0.is_invalid() {
        Err(windows::core::Error::from_thread())
    } else {
        Ok(font)
    }
}
unsafe extern "system" fn options_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: OS creation structure contains the stable boxed OptionsState.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const OptionsState;
    if !pointer.is_null() {
        // SAFETY: owner keeps the Box alive until DestroyWindow returns.
        let state = unsafe { &*pointer };
        match message {
            WM_COMMAND if wp.0 & 0xffff == usize::from(APPLY) => {
                let status = state.save(hwnd).map_or_else(
                    |error| l10n::format("应用结果：{0}", &[&error.to_string()]),
                    |()| l10n::text("已保存并应用。宽度 0 表示不占用任务栏空间。").into(),
                );
                let status: Vec<_> = status.encode_utf16().chain(Some(0)).collect();
                if let Ok(control) = unsafe { GetDlgItem(Some(hwnd), i32::from(STATUS)) } {
                    unsafe {
                        let _ = SetWindowTextW(control, PCWSTR(status.as_ptr()));
                    }
                }
                return LRESULT(0);
            }
            WM_CLOSE | WM_COMMAND
                if message == WM_CLOSE || wp.0 & 0xffff == usize::from(CLOSE_OPTIONS) =>
            {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let _ = state.layout(hwnd, u32::try_from(wp.0 & 0xffff).unwrap_or(96).max(96));
                return LRESULT(0);
            }
            WM_NCDESTROY => unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            },
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
