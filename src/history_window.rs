//! Native daily traffic list; displaying a row never records traffic.
#![allow(
    unsafe_code,
    reason = "audited UI-thread-owned common control boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{cell::RefCell, mem::size_of};
use traffic_monitor_rs::{history::DailyTraffic, monitor::HistorySnapshot};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::{
            Controls::{
                ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LVCF_TEXT,
                LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_DELETEALLITEMS, LVM_INSERTCOLUMNW,
                LVM_INSERTITEMW, LVM_SETITEMTEXTW, LVS_REPORT, WC_LISTVIEWW,
            },
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, HMENU,
                IDC_ARROW, IsDialogMessageW, IsWindow, LoadCursorW, MSG, RegisterClassW, SW_HIDE,
                SW_RESTORE, SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WNDCLASSW, WS_BORDER, WS_CAPTION,
                WS_CHILD, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

pub const OPEN_HISTORY: u16 = 40500;
const LIST: i32 = 1600;
const STATUS: i32 = 1601;

pub struct HistoryWindow {
    hwnd: HWND,
    rows: RefCell<Vec<DailyTraffic>>,
}
impl HistoryWindow {
    pub fn create(parent: HWND) -> windows::core::Result<Self> {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>())
                .expect("common control size fits DWORD"),
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        // SAFETY: initialized structure is valid for this synchronous call.
        if !unsafe { InitCommonControlsEx(&raw const controls) }.as_bool() {
            return Err(windows::core::Error::from_thread());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.History.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: shared system cursor requires no destruction.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: desktop creates one history window per process, keeping its class for that lifetime.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // SAFETY: all strings are static; this UI thread owns parent and created window.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                w!("TrafficMonitor Rust — 历史流量"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                540,
                Some(parent),
                None,
                None,
                None,
            )?
        };
        let result = Self {
            hwnd,
            rows: RefCell::new(Vec::new()),
        };
        result.initialize()?;
        Ok(result)
    }

    fn initialize(&self) -> windows::core::Result<()> {
        // SAFETY: child controls are owned by this live UI-thread window; buffers are copied synchronously.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(
                    "本地日期；单位：字节（B）。旧总量方向未知时，上传/下载仅列已知部分，合计包括未知。\n有效区间归入结束时的本地日期；中断期间不补造数据。关闭此窗仍继续记录。"
                ),
                WS_CHILD | WS_VISIBLE,
                16,
                12,
                715,
                50,
                Some(self.hwnd),
                None,
                None,
                None,
            )?;
            let list = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                WC_LISTVIEWW,
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(LVS_REPORT),
                16,
                70,
                715,
                310,
                Some(self.hwnd),
                Some(HMENU(LIST as usize as *mut _)),
                None,
                None,
            )?;
            for (index, (text, width)) in [
                ("本地日期", 140),
                ("上传（B）", 180),
                ("下载（B）", 180),
                ("合计（B）", 190),
            ]
            .iter()
            .enumerate()
            {
                let mut text = wide(text);
                let column = LVCOLUMNW {
                    mask: LVCF_TEXT | LVCF_WIDTH,
                    cx: *width,
                    pszText: PWSTR(text.as_mut_ptr()),
                    ..Default::default()
                };
                if SendMessageW(
                    list,
                    LVM_INSERTCOLUMNW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const column) as isize)),
                )
                .0 == -1
                {
                    return Err(windows::core::Error::from_thread());
                }
            }
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!("历史加载中…"),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | WINDOW_STYLE(
                        (windows::Win32::UI::WindowsAndMessaging::ES_READONLY
                            | windows::Win32::UI::WindowsAndMessaging::ES_MULTILINE)
                            as u32,
                    ),
                16,
                392,
                715,
                95,
                Some(self.hwnd),
                Some(HMENU(STATUS as usize as *mut _)),
                None,
                None,
            )?;
        }
        Ok(())
    }

    pub fn refresh(&self, snapshot: &HistorySnapshot) -> windows::core::Result<()> {
        let status = wide(&snapshot.status);
        // SAFETY: known control IDs belong to this live owned window.
        unsafe {
            SetWindowTextW(
                GetDlgItem(Some(self.hwnd), STATUS)?,
                PCWSTR(status.as_ptr()),
            )?;
        }
        if *self.rows.borrow() == snapshot.rows {
            return Ok(());
        }
        // SAFETY: all pointers below reference initialized local structures and strings for synchronous messages.
        unsafe {
            let list = GetDlgItem(Some(self.hwnd), LIST)?;
            SendMessageW(list, LVM_DELETEALLITEMS, None, None);
            for (index, day) in snapshot.rows.iter().enumerate() {
                for (column, text) in [
                    day.date.to_string(),
                    if day.directional_complete() {
                        day.upload_bytes.to_string()
                    } else {
                        format!("已知 {}（含未知拆分）", day.upload_bytes)
                    },
                    if day.directional_complete() {
                        day.download_bytes.to_string()
                    } else {
                        format!("已知 {}（含未知拆分）", day.download_bytes)
                    },
                    day.total_bytes().to_string(),
                ]
                .iter()
                .enumerate()
                {
                    let mut text = wide(text);
                    let item = LVITEMW {
                        mask: LVIF_TEXT,
                        iItem: i32::try_from(index).expect("history rows fit native list"),
                        iSubItem: i32::try_from(column).expect("four columns"),
                        pszText: PWSTR(text.as_mut_ptr()),
                        ..Default::default()
                    };
                    let message = if column == 0 {
                        LVM_INSERTITEMW
                    } else {
                        LVM_SETITEMTEXTW
                    };
                    let result = SendMessageW(
                        list,
                        message,
                        Some(WPARAM(index)),
                        Some(LPARAM((&raw const item) as isize)),
                    );
                    if (column == 0 && result.0 == -1) || (column > 0 && result.0 == 0) {
                        return Err(windows::core::Error::from_thread());
                    }
                }
            }
        }
        self.rows.replace(snapshot.rows.clone());
        Ok(())
    }

    pub fn show(&self) {
        // SAFETY: this UI thread owns the live modeless window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: window and message belong to the same UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for HistoryWindow {
    fn drop(&mut self) {
        // SAFETY: ownership stays on the UI thread and the window is destroyed once.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_CLOSE {
        // SAFETY: hiding retains the view; recording belongs to the sampling worker.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return LRESULT(0);
    }
    // SAFETY: unhandled messages retain their original Win32 arguments.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
