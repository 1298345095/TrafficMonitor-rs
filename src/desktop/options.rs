#![allow(
    unsafe_code,
    reason = "UI-thread native options tabs and owned child controls"
)]
use super::{
    CONNECTION_CHOICE, CRASHES_CONTROL, DEBUG_CONTROL, LOGS_CONTROL, MEMORY_LABEL, TRAY_SETTINGS,
    native::wide,
};
use crate::{
    geolocation_settings_window::OPEN_GEO_DATABASE,
    language_window::OPEN_LANGUAGE,
    login_window::OPEN_LOGIN_SETTINGS,
    notification_window::OPEN_NOTIFICATIONS,
    process_details_window::OPEN_PROCESS_DETAILS,
    process_import_window::OPEN_PROCESS_IMPORT,
    process_ranking_window::{OPEN_PROCESS_RANKING, OPEN_RANKING_OPTIONS},
    settings_controls::{APPLY_DISPLAY_SETTINGS, SettingsControls},
    shortcut_window::OPEN_SHORTCUTS,
};
use std::mem::size_of;
use traffic_monitor_rs::{
    floating::{
        FULLSCREEN_FLOATING, LOCK_FLOATING, MOUSE_THROUGH_FLOATING, OPACITY_CHOICES,
        OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING, SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    localization,
    native_ui_dpi::create_window,
    skins::CHOOSE_SKIN,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{
            Controls::{
                BST_CHECKED, BST_UNCHECKED, CheckDlgButton, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
                InitCommonControlsEx, NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW,
                TCM_SETCURSEL, TCN_SELCHANGE,
            },
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            WindowsAndMessaging::{
                BS_AUTOCHECKBOX, BS_GROUPBOX, BS_TYPEMASK, CB_ADDSTRING, CB_GETCURSEL,
                CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, GetClientRect, GetDlgCtrlID,
                GetDlgItem, HMENU, HWND_BOTTOM, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SendMessageW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
                WS_CHILD, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::{PCWSTR, w},
};

// Original-style options pages. Controls retain their existing command IDs and save owners.

pub const TABS: i32 = 45500;
pub const CLOSE: u16 = 45501;
pub const OPACITY: u16 = 45502;

pub struct Options {
    root: HWND,
    tabs: HWND,
    pages: [Vec<HWND>; 4],
    opacity: HWND,
}

impl Options {
    #[allow(
        clippy::too_many_lines,
        reason = "one declarative options hierarchy with four native pages"
    )]
    pub fn create(root: HWND, settings: &SettingsControls) -> windows::core::Result<Self> {
        let _context = traffic_monitor_rs::native_ui_dpi::enter(root)?;
        // SAFETY: initialization and all creation stay on the desktop's UI thread.
        unsafe {
            let common = INITCOMMONCONTROLSEX {
                dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>())
                    .expect("native control size"),
                dwICC: ICC_TAB_CLASSES,
            };
            InitCommonControlsEx(&raw const common).ok()?;
            let tabs = create_window(
                WINDOW_EX_STYLE::default(),
                w!("SysTabControl32"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                16,
                16,
                710,
                34,
                Some(root),
                Some(HMENU(TABS as usize as *mut _)),
                None,
                None,
            )?;
            for (index, title) in ["主窗口设置", "任务栏窗口设置", "常规设置", "进程监控"]
                .into_iter()
                .enumerate()
            {
                let mut text = wide(localization::text(title));
                let item = TCITEMW {
                    mask: TCIF_TEXT,
                    pszText: windows::core::PWSTR(text.as_mut_ptr()),
                    ..Default::default()
                };
                if SendMessageW(
                    tabs,
                    TCM_INSERTITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const item) as isize)),
                )
                .0 < 0
                {
                    return Err(windows::core::Error::from_thread());
                }
            }
            let mut pages: [Vec<HWND>; 4] = std::array::from_fn(|_| Vec::new());
            for (id, bounds) in [
                (MEMORY_LABEL, [32, 122, 680, 28]),
                (i32::from(CONNECTION_CHOICE), [32, 86, 680, 220]),
                (1201, [32, 160, 680, 28]),
                (1202, [32, 192, 680, 28]),
                (1203, [32, 224, 680, 28]),
                (1204, [32, 256, 680, 28]),
                (i32::from(TRAY_SETTINGS), [240, 506, 220, 30]),
                (i32::from(OPEN_SHORTCUTS), [500, 76, 224, 30]),
                (i32::from(DEBUG_CONTROL), [20, 506, 200, 30]),
                (i32::from(LOGS_CONTROL), [240, 506, 210, 30]),
                (i32::from(CRASHES_CONTROL), [480, 506, 244, 30]),
                (1005, [20, 546, 600, 28]),
            ] {
                traffic_monitor_rs::native_ui_dpi::position(GetDlgItem(Some(root), id)?, bounds)?;
            }
            for id in [1002, 1005] {
                let _ = ShowWindow(GetDlgItem(Some(root), id)?, SW_HIDE);
            }
            for id in [
                MEMORY_LABEL,
                i32::from(CONNECTION_CHOICE),
                1201,
                1202,
                1203,
                1204,
                i32::from(TRAY_SETTINGS),
            ] {
                pages[0].push(GetDlgItem(Some(root), id)?);
            }
            pages[1].extend(
                settings
                    .taskbar_widgets()
                    .iter()
                    .copied()
                    .filter(|window| !matches!(GetDlgCtrlID(*window), 1507 | 40400)),
            );
            pages[2].extend_from_slice(settings.hardware_widgets());
            for id in [
                i32::from(DEBUG_CONTROL),
                i32::from(LOGS_CONTROL),
                i32::from(CRASHES_CONTROL),
                i32::from(OPEN_SHORTCUTS),
            ] {
                pages[2].push(GetDlgItem(Some(root), id)?);
            }
            let normal = WINDOW_STYLE::default();
            let group = WINDOW_STYLE(BS_GROUPBOX as u32);
            let check = WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32);
            for (page, class, title, id, bounds, style) in [
                (0, w!("BUTTON"), "当前监控", 0, [20, 62, 704, 246], group),
                (0, w!("BUTTON"), "主窗口行为", 0, [20, 322, 704, 168], group),
                (
                    0,
                    w!("BUTTON"),
                    "显示主窗口",
                    SHOW_FLOATING,
                    [32, 351, 200, 28],
                    check,
                ),
                (
                    0,
                    w!("BUTTON"),
                    "置顶",
                    TOPMOST_FLOATING,
                    [270, 351, 180, 28],
                    check,
                ),
                (
                    0,
                    w!("BUTTON"),
                    "鼠标穿透",
                    MOUSE_THROUGH_FLOATING,
                    [500, 351, 200, 28],
                    check,
                ),
                (
                    0,
                    w!("BUTTON"),
                    "锁定位置",
                    LOCK_FLOATING,
                    [32, 391, 200, 28],
                    check,
                ),
                (
                    0,
                    w!("BUTTON"),
                    "全屏时隐藏",
                    FULLSCREEN_FLOATING,
                    [270, 391, 220, 28],
                    check,
                ),
                (0, w!("STATIC"), "不透明度", 0, [32, 440, 90, 24], normal),
                (
                    0,
                    w!("BUTTON"),
                    "更换皮肤…",
                    CHOOSE_SKIN,
                    [20, 506, 200, 30],
                    WS_TABSTOP,
                ),
                (
                    0,
                    w!("BUTTON"),
                    "恢复位置与鼠标操作",
                    RECOVER_FLOATING,
                    [480, 506, 244, 30],
                    WS_TABSTOP,
                ),
                (
                    1,
                    w!("BUTTON"),
                    "显示任务栏窗口",
                    SHOW_TASKBAR,
                    [32, 54, 330, 24],
                    check,
                ),
                (
                    2,
                    w!("BUTTON"),
                    "界面语言…",
                    OPEN_LANGUAGE,
                    [20, 76, 220, 30],
                    WS_TABSTOP,
                ),
                (
                    2,
                    w!("BUTTON"),
                    "登录与进程采集设置…",
                    OPEN_LOGIN_SETTINGS,
                    [260, 76, 220, 30],
                    WS_TABSTOP,
                ),
                (
                    2,
                    w!("BUTTON"),
                    "流量与内存提醒…",
                    OPEN_NOTIFICATIONS,
                    [20, 120, 220, 30],
                    WS_TABSTOP,
                ),
                (
                    2,
                    w!("BUTTON"),
                    "归属地数据库管理…",
                    OPEN_GEO_DATABASE,
                    [260, 120, 220, 30],
                    WS_TABSTOP,
                ),
                (3, w!("STATIC"), "进程监控", 0, [24, 76, 660, 28], normal),
                (
                    3,
                    w!("STATIC"),
                    "查看实时流量、连接和累计流量；采集设置集中在服务面板。",
                    0,
                    [24, 116, 660, 52],
                    normal,
                ),
                (
                    3,
                    w!("BUTTON"),
                    "实时进程详情…",
                    OPEN_PROCESS_DETAILS,
                    [24, 188, 320, 36],
                    WS_TABSTOP,
                ),
                (
                    3,
                    w!("BUTTON"),
                    "进程 Top 5 排行…",
                    OPEN_PROCESS_RANKING,
                    [384, 188, 320, 36],
                    WS_TABSTOP,
                ),
                (
                    3,
                    w!("BUTTON"),
                    "排行与透明区域选项…",
                    OPEN_RANKING_OPTIONS,
                    [24, 244, 320, 36],
                    WS_TABSTOP,
                ),
                (
                    3,
                    w!("BUTTON"),
                    "可选采集服务…",
                    crate::service_panel::OPEN,
                    [384, 244, 320, 36],
                    WS_TABSTOP,
                ),
                (
                    3,
                    w!("BUTTON"),
                    "导入进程监控设置与历史…",
                    OPEN_PROCESS_IMPORT,
                    [24, 320, 680, 32],
                    WS_TABSTOP,
                ),
            ] {
                pages[page].push(child(root, class, title, id, bounds, style)?);
            }
            let opacity = child(
                root,
                w!("COMBOBOX"),
                "",
                OPACITY,
                [130, 434, 180, 160],
                WS_TABSTOP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            )?;
            for value in ["100%", "80%", "60%", "40%"] {
                let value = wide(value);
                SendMessageW(
                    opacity,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(value.as_ptr() as isize)),
                );
            }
            pages[0].push(opacity);
            child(
                root,
                w!("BUTTON"),
                "关闭",
                CLOSE,
                [640, 550, 84, 32],
                WS_TABSTOP,
            )?;
            let options = Self {
                root,
                tabs,
                pages,
                opacity,
            };
            options.resize();
            options.select(0);
            Ok(options)
        }
    }

    pub fn select(&self, selected: usize) {
        if selected >= self.pages.len() {
            return;
        }
        // SAFETY: every borrowed child is retained by this live root; no settings are read/saved.
        unsafe {
            let focus = GetFocus();
            let hidden_focus = self
                .pages
                .iter()
                .enumerate()
                .any(|(index, controls)| index != selected && controls.contains(&focus));
            if hidden_focus {
                let _ = SetFocus(Some(self.tabs));
            }
            for (index, controls) in self.pages.iter().enumerate() {
                for &control in controls {
                    let _ = ShowWindow(control, if index == selected { SW_SHOW } else { SW_HIDE });
                }
            }
            SendMessageW(self.tabs, TCM_SETCURSEL, Some(WPARAM(selected)), None);
            let _ = windows::Win32::Graphics::Gdi::RedrawWindow(
                Some(self.root),
                None,
                None,
                windows::Win32::Graphics::Gdi::RDW_INVALIDATE
                    | windows::Win32::Graphics::Gdi::RDW_ERASE
                    | windows::Win32::Graphics::Gdi::RDW_ALLCHILDREN,
            );
        }
    }

    pub fn notify(&self, parameter: LPARAM) -> bool {
        if parameter.0 == 0 {
            return false;
        }
        // SAFETY: WM_NOTIFY begins with a native NMHDR, borrowed for this synchronous callback.
        unsafe {
            let header = &*(parameter.0 as *const NMHDR);
            if header.hwndFrom != self.tabs || header.code != TCN_SELCHANGE {
                return false;
            }
            if let Ok(index) = usize::try_from(SendMessageW(self.tabs, TCM_GETCURSEL, None, None).0)
            {
                self.select(index);
            }
        }
        true
    }

    pub fn resize(&self) {
        // SAFETY: these adapter-created controls and their logical bounds belong to this root.
        unsafe {
            let mut client = windows::Win32::Foundation::RECT::default();
            if GetClientRect(self.root, &raw mut client).is_err() {
                return;
            }
            let width = traffic_monitor_rs::native_ui_dpi::logical(self.root, client.right);
            let height = traffic_monitor_rs::native_ui_dpi::logical(self.root, client.bottom);
            for (id, bounds) in [
                (TABS, [16, 16, width - 32, 34]),
                (i32::from(CLOSE), [width - 104, height - 50, 84, 32]),
                (
                    i32::from(APPLY_DISPLAY_SETTINGS),
                    [width - 244, height - 50, 120, 32],
                ),
                (1507, [20, height - 50, width - 284, 36]),
            ] {
                if let Ok(control) = GetDlgItem(Some(self.root), id) {
                    let _ = traffic_monitor_rs::native_ui_dpi::position(control, bounds);
                }
            }
        }
    }

    pub fn update_window(&self, settings: &traffic_monitor_rs::floating::FloatingSettings) {
        // SAFETY: checkbox/value updates stay on the root's UI thread and do not send commands.
        unsafe {
            for (command, checked) in [
                (SHOW_FLOATING, settings.visible),
                (SHOW_TASKBAR, settings.taskbar_visible),
                (TOPMOST_FLOATING, settings.always_on_top),
                (LOCK_FLOATING, settings.locked),
                (MOUSE_THROUGH_FLOATING, settings.click_through),
                (FULLSCREEN_FLOATING, settings.hide_fullscreen),
            ] {
                let _ = CheckDlgButton(
                    self.root,
                    i32::from(command),
                    if checked { BST_CHECKED } else { BST_UNCHECKED },
                );
            }
            let index = OPACITY_CHOICES
                .iter()
                .position(|value| *value == settings.opacity.unwrap_or(100))
                .unwrap_or(0);
            SendMessageW(self.opacity, CB_SETCURSEL, Some(WPARAM(index)), None);
        }
    }

    pub fn opacity_command(&self, wp: WPARAM) -> Option<u16> {
        if wp.0 & 0xffff != usize::from(OPACITY) || wp.0 >> 16 != CBN_SELCHANGE as usize {
            return None;
        }
        // SAFETY: value-only query to this owned dropdown.
        let index = unsafe { SendMessageW(self.opacity, CB_GETCURSEL, None, None).0 };
        u16::try_from(index)
            .ok()
            .filter(|index| *index < 4)
            .map(|index| OPACITY_FLOATING + index)
    }
}

fn child(
    parent: HWND,
    class: PCWSTR,
    text: &'static str,
    id: u16,
    bounds: [i32; 4],
    style: WINDOW_STYLE,
) -> windows::core::Result<HWND> {
    let text = wide(localization::text(text));
    // SAFETY: the desktop owns this root; Win32 copies class/title synchronously.
    unsafe {
        let window = create_window(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            bounds[0],
            bounds[1],
            bounds[2],
            bounds[3],
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )?;
        if style.0 & BS_TYPEMASK as u32 == BS_GROUPBOX as u32 {
            SetWindowPos(
                window,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )?;
        }
        Ok(window)
    }
}
