//! Fixed-size Top 5 view. The desktop feeds one shared ranking; visibility owns no lease.
#![allow(unsafe_code, reason = "audited UI-thread Win32/GDI ownership boundary")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use traffic_monitor_rs::{
    display_settings::NetworkUnit,
    process_icons::ProcessIconCache,
    process_monitor::{CaptureState, Direction},
    process_ranking::{ProcessRanking, ProcessRankingSettings},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
            CreateCompatibleDC, CreateFontW, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT,
            DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
            GetStockObject, GetTextExtentPoint32W, HBRUSH, HDC, HFONT, InvalidateRect,
            OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode, SetTextColor,
            TRANSPARENT, WHITE_BRUSH,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CREATESTRUCTW, CW_USEDEFAULT,
                CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyWindow, DrawIconEx,
                GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, HICON, HMENU, IDC_ARROW,
                IDI_APPLICATION, IsDialogMessageW, IsWindow, LoadCursorW, LoadIconW, MSG,
                PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE, SendMessageW,
                SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_ERASEBKGND, WM_NCCREATE,
                WM_NCDESTROY, WM_PAINT, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD,
                WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_PROCESS_RANKING: u16 = 41800;
const SHOW_NAMES: u16 = 41801;
const CLOSE: u16 = 41802;
const DETAILS: u16 = 41803;
const CLASS: PCWSTR = w!("TrafficMonitorRs.ProcessRanking.v1");

struct Font(HFONT);
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: owned font is no longer selected in a DC or used by a live control.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}
struct State {
    parent: HWND,
    model: Rc<RefCell<ProcessRanking>>,
    preferences: Rc<RefCell<ProcessRankingSettings>>,
    root: PathBuf,
    unit: Cell<NetworkUnit>,
    status: RefCell<String>,
    preference_error: RefCell<String>,
    visible: Cell<bool>,
    icons: RefCell<Option<ProcessIconCache>>,
    default_icon: HICON,
    names: Cell<HWND>,
    dpi: u32,
    font: Font,
}
pub struct ProcessRankingWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl ProcessRankingWindow {
    pub fn create(
        parent: HWND,
        model: Rc<RefCell<ProcessRanking>>,
        preferences: Rc<RefCell<ProcessRankingSettings>>,
        root: PathBuf,
    ) -> windows::core::Result<Self> {
        // SAFETY: reads this UI thread's owned parent; font and shared system resources are distinct.
        let dpi = unsafe { GetDpiForWindow(parent) }.max(96);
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
            return Err(windows::core::Error::from_thread());
        }
        let state = Box::new(State {
            parent,
            model,
            preferences,
            root,
            unit: Cell::new(NetworkUnit::Kibibytes),
            status: RefCell::new(String::new()),
            preference_error: RefCell::new(String::new()),
            visible: Cell::new(false),
            icons: RefCell::new(ProcessIconCache::start().ok()),
            // SAFETY: system icon is borrowed and must not be destroyed by this view.
            default_icon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
            names: Cell::new(HWND::default()),
            dpi,
            font,
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: CLASS,
            // SAFETY: shared cursor has process lifetime.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: repeated registration may report class-already-exists; the same static procedure is used.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: Box address remains stable until the owned HWND is destroyed.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("TrafficMonitor Rust — 进程 Top 5"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                scale(650, dpi),
                scale(620, dpi),
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        window.state.names.set(child(
            hwnd,
            "任务栏显示进程名",
            SHOW_NAMES,
            [18, 510, 260, 30],
            dpi,
            WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            window.state.font.0,
        )?);
        child(
            hwnd,
            "查看详细",
            DETAILS,
            [365, 510, 115, 30],
            dpi,
            WINDOW_STYLE::default(),
            window.state.font.0,
        )?;
        child(
            hwnd,
            "关闭",
            CLOSE,
            [495, 510, 115, 30],
            dpi,
            WINDOW_STYLE::default(),
            window.state.font.0,
        )?;
        // SAFETY: control belongs to this view; checked state is scalar.
        unsafe {
            SendMessageW(
                window.state.names.get(),
                BM_SETCHECK,
                Some(WPARAM(usize::from(
                    window.state.preferences.borrow().show_process_name,
                ))),
                None,
            )
        };
        Ok(window)
    }
    pub fn show(&self) {
        self.state.visible.set(true);
        self.state.update_icons();
        // SAFETY: retained window belongs to this thread; no mutable borrow crosses these calls.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    pub fn show_direction(&self, direction: Direction) {
        let title = if direction == Direction::Upload {
            w!("TrafficMonitor Rust — 进程上传 Top 5 / 下载 Top 5")
        } else {
            w!("TrafficMonitor Rust — 进程下载 Top 5 / 上传 Top 5")
        };
        // SAFETY: static title copied synchronously into this owned window.
        let _ = unsafe { SetWindowTextW(self.hwnd, title) };
        self.show();
    }
    pub fn refresh(&self, unit: NetworkUnit, status: &str) {
        self.state.unit.set(unit);
        self.state
            .status
            .replace(status.lines().next().unwrap_or(status).to_owned());
        if self.state.visible.get() {
            self.state.update_icons();
            // SAFETY: invalidation schedules a paint; it does not synchronously borrow state.
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
    }
    pub fn translate_dialog(&self, message: &MSG) -> bool {
        // SAFETY: same-thread live window and message obtained from its message queue.
        self.state.visible.get() && unsafe { IsDialogMessageW(self.hwnd, message) }.as_bool()
    }
}
impl Drop for ProcessRankingWindow {
    fn drop(&mut self) {
        // SAFETY: destroy before dropping Box, font, icons, and control storage.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn update_icons(&self) {
        if let Some(cache) = self.icons.borrow_mut().as_mut() {
            cache.poll();
            let model = self.model.borrow();
            for direction in [Direction::Upload, Direction::Download] {
                for row in model.top(direction) {
                    cache.request(&row.identity);
                }
            }
        }
    }
    fn save_preference(&self) {
        let mut candidate = self.preferences.borrow().clone();
        // SAFETY: scalar query to this window's checkbox; no borrowed pointer crosses the call.
        candidate.show_process_name =
            unsafe { SendMessageW(self.names.get(), BM_GETCHECK, None, None) }.0 == 1;
        match candidate.save(&self.root) {
            Ok(()) => {
                self.preferences.replace(candidate);
                self.preference_error.replace("设置已保存。".into());
            }
            Err(error) => {
                self.preference_error
                    .replace(format!("无法保存进程排行设置：{error}"));
                // SAFETY: restore visible state to the preference actually in effect.
                unsafe {
                    SendMessageW(
                        self.names.get(),
                        BM_SETCHECK,
                        Some(WPARAM(usize::from(
                            self.preferences.borrow().show_process_name,
                        ))),
                        None,
                    )
                };
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "draw both Top 5 sections under one model/cache borrow and matched font selection"
    )]
    fn paint(&self, dc: HDC, bounds: RECT) {
        // SAFETY: caller provides a paint DC/bitmap, and all object selections are restored.
        unsafe {
            FillRect(dc, &raw const bounds, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let previous = SelectObject(dc, self.font.0.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0));
            let model = self.model.borrow();
            let state_text = match model.state() {
                CaptureState::Available => "当前有效采样；近期空闲进程显示零速率",
                CaptureState::Interrupted => "采样中断，当前速率不可用",
                CaptureState::Starting => "正在启动进程采样…",
                CaptureState::Idle => "进程监控未启用；请在采集服务中启用",
                CaptureState::Failed => "采集服务不可用，当前速率不可用",
            };
            text(
                dc,
                state_text,
                [18, 12, 612, 25],
                self.dpi,
                DT_LEFT | DT_END_ELLIPSIS,
            );
            text(
                dc,
                &self.status.borrow(),
                [18, 40, 612, 24],
                self.dpi,
                DT_LEFT | DT_END_ELLIPSIS,
            );
            let icons = self.icons.borrow();
            for (direction, y) in [(Direction::Upload, 76), (Direction::Download, 282)] {
                text(
                    dc,
                    if direction == Direction::Upload {
                        "↑ 上传 Top 5"
                    } else {
                        "↓ 下载 Top 5"
                    },
                    [18, y, 612, 28],
                    self.dpi,
                    DT_LEFT,
                );
                let rows = model.top(direction);
                if rows.is_empty() {
                    text(
                        dc,
                        if model.state() == CaptureState::Available {
                            "暂无近期活跃进程 · 0.0 B/s"
                        } else {
                            "— 当前无有效速率 —"
                        },
                        [45, y + 34, 565, 28],
                        self.dpi,
                        DT_LEFT,
                    );
                }
                for (index, row) in rows.iter().enumerate() {
                    let row_y = y + 32 + i32::try_from(index).expect("Top 5 row") * 32;
                    let icon = icons
                        .as_ref()
                        .and_then(|cache| cache.icon(&row.identity))
                        .unwrap_or(self.default_icon);
                    let _ = DrawIconEx(
                        dc,
                        scale(18, self.dpi),
                        scale(row_y + 6, self.dpi),
                        icon,
                        scale(18, self.dpi),
                        scale(18, self.dpi),
                        0,
                        None,
                        DI_NORMAL,
                    );
                    let rate = self.unit.get().format(row.rate(direction));
                    let mut size = SIZE::default();
                    let _ = GetTextExtentPoint32W(
                        dc,
                        &rate.encode_utf16().collect::<Vec<_>>(),
                        &raw mut size,
                    );
                    let right = scale(610, self.dpi);
                    let name_right =
                        (right - size.cx - scale(12, self.dpi)).max(scale(46, self.dpi));
                    let mut name_bounds = RECT {
                        left: scale(46, self.dpi),
                        top: scale(row_y, self.dpi),
                        right: name_right,
                        bottom: scale(row_y + 30, self.dpi),
                    };
                    let name = format!("[{}] {}", row.identity.pid, row.identity.name);
                    DrawTextW(
                        dc,
                        &mut name.encode_utf16().collect::<Vec<_>>(),
                        &raw mut name_bounds,
                        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                    );
                    let mut rate_bounds = RECT {
                        left: (right - size.cx).max(scale(18, self.dpi)),
                        top: name_bounds.top,
                        right,
                        bottom: name_bounds.bottom,
                    };
                    DrawTextW(
                        dc,
                        &mut rate.encode_utf16().collect::<Vec<_>>(),
                        &raw mut rate_bounds,
                        DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
                    );
                }
            }
            text(
                dc,
                &self.preference_error.borrow(),
                [18, 548, 595, 24],
                self.dpi,
                DT_LEFT | DT_END_ELLIPSIS,
            );
            SelectObject(dc, previous);
        }
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}
fn text(
    dc: HDC,
    value: &str,
    rect: [i32; 4],
    dpi: u32,
    align: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    // DrawTextW's ellipsis path reads the buffer even for count zero. Rust's
    // empty Vec has a dangling non-null pointer, so omit an empty label.
    if value.is_empty() {
        return;
    }
    let [x, y, width, height] = rect;
    let mut bounds = RECT {
        left: scale(x, dpi),
        top: scale(y, dpi),
        right: scale(x + width, dpi),
        bottom: scale(y + height, dpi),
    };
    // SAFETY: writable text/rectangle buffers live for this synchronous paint call.
    unsafe {
        DrawTextW(
            dc,
            &mut value.encode_utf16().collect::<Vec<_>>(),
            &raw mut bounds,
            align | DT_SINGLELINE | DT_VCENTER,
        );
    }
}
fn child(
    parent: HWND,
    title: &str,
    id: u16,
    rect: [i32; 4],
    dpi: u32,
    style: WINDOW_STYLE,
    font: HFONT,
) -> windows::core::Result<HWND> {
    let title: Vec<_> = title.encode_utf16().chain(Some(0)).collect();
    let [x, y, width, height] = rect;
    // SAFETY: parent is live, text copied, and control ID is an integer.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(title.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            scale(x, dpi),
            scale(y, dpi),
            scale(width, dpi),
            scale(height, dpi),
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )?
    };
    // SAFETY: font is owned until after this control is destroyed.
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        )
    };
    Ok(hwnd)
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: OS supplies CREATESTRUCTW containing the stable boxed state.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: pointer is populated only during the live Box/window lifetime.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        // SAFETY: view owner keeps Box alive; handlers use short interior borrows.
        let state = unsafe { &*pointer };
        match message {
            WM_CLOSE => {
                state.visible.set(false);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_COMMAND => {
                match u16::try_from(wp.0 & 0xffff).unwrap_or(0) {
                    SHOW_NAMES => {
                        state.save_preference();
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                    CLOSE => {
                        state.visible.set(false);
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                    DETAILS => {
                        // SAFETY: scalar command to same-thread desktop owner; no lease changes.
                        let _ = unsafe {
                            PostMessageW(Some(state.parent), WM_COMMAND, WPARAM(41700), LPARAM(0))
                        };
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: BeginPaint/EndPaint pair; bitmap/DC selections are restored before deletion.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &raw mut paint);
                    let mut bounds = RECT::default();
                    let _ = GetClientRect(hwnd, &raw mut bounds);
                    let memory = CreateCompatibleDC(Some(dc));
                    let bitmap =
                        CreateCompatibleBitmap(dc, bounds.right.max(1), bounds.bottom.max(1));
                    if !memory.is_invalid() && !bitmap.is_invalid() {
                        let previous = SelectObject(memory, bitmap.into());
                        state.paint(memory, bounds);
                        let _ = BitBlt(
                            dc,
                            0,
                            0,
                            bounds.right,
                            bounds.bottom,
                            Some(memory),
                            0,
                            0,
                            SRCCOPY,
                        );
                        SelectObject(memory, previous);
                    } else {
                        state.paint(dc, bounds);
                    }
                    if !bitmap.is_invalid() {
                        let _ = DeleteObject(bitmap.into());
                    }
                    if !memory.is_invalid() {
                        let _ = DeleteDC(memory);
                    }
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: unhandled OS message values are forwarded unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
