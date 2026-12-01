//! A nearly transparent layered child retains native mouse hit testing (alpha zero does not).
use super::{
    BeginPaint, COLORREF, CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW,
    DestroyWindow, EndPaint, FillRect, GWLP_USERDATA, GetStockObject, GetWindowLongPtrW, HBRUSH,
    HWND, IsWindow, LPARAM, LRESULT, LWA_ALPHA, PAINTSTRUCT, PCWSTR, PostMessageW, RECT,
    RegisterClassW, SW_SHOWNOACTIVATE, SetLayeredWindowAttributes, SetWindowLongPtrW, ShowWindow,
    TASKBAR_MENU_MESSAGE, TASKBAR_PROCESS_MESSAGE, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
    WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WNDCLASSW, WPARAM, WS_CHILD, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, client_origin, failure, set_client_cursor, w,
};

const AREA_CLASS: PCWSTR = w!("TrafficMonitorRs.RankingArea.v1");
struct State {
    controller: HWND,
}
pub(super) struct RankingArea {
    window: HWND,
    state: Box<State>,
}
impl RankingArea {
    pub(super) fn create(
        parent: HWND,
        controller: HWND,
        bounds: RECT,
        show: bool,
    ) -> Result<Self, String> {
        let state = Box::new(State { controller });
        let class = WNDCLASSW {
            lpfnWndProc: Some(area_proc),
            lpszClassName: AREA_CLASS,
            style: CS_DBLCLKS,
            ..Default::default()
        };
        // SAFETY: static class/procedure; the Box stays stable until after window destruction.
        unsafe {
            RegisterClassW(&raw const class);
        }
        let origin = client_origin(parent, bounds.left, bounds.top)?;
        let window = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE,
                AREA_CLASS,
                w!(""),
                WS_CHILD,
                origin.x,
                origin.y,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )
        }
        .map_err(|error| failure("create ranking area", error))?;
        let area = Self { window, state };
        // SAFETY: alpha 1 makes the reserved strip visually transparent but clickable.
        unsafe {
            SetLayeredWindowAttributes(window, COLORREF(0), 1, LWA_ALPHA)
                .map_err(|error| failure("ranking area opacity", error))?;
            if show {
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            }
        }
        Ok(area)
    }
    pub(super) fn hwnd(&self) -> Option<HWND> {
        // SAFETY: unique boxed state distinguishes a live owned child from a recycled HWND.
        unsafe {
            (IsWindow(Some(self.window)).as_bool()
                && GetWindowLongPtrW(self.window, GWLP_USERDATA)
                    == (&raw const *self.state) as isize)
                .then_some(self.window)
        }
    }
}
impl Drop for RankingArea {
    fn drop(&mut self) {
        if let Some(window) = self.hwnd() {
            // SAFETY: destroy before releasing callback state, even after external reparenting.
            let _ = unsafe { DestroyWindow(window) };
        }
    }
}
unsafe extern "system" fn area_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if set_client_cursor(message, lp) {
        return LRESULT(1);
    }
    if message == WM_NCCREATE {
        // SAFETY: OS creation struct carries our stable Box pointer.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
    }
    // SAFETY: owner retains State until DestroyWindow returns.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        let state = unsafe { &*pointer };
        if message == WM_LBUTTONDBLCLK {
            // The surrounding click/up sequence belongs to ranking interaction only.
            return LRESULT(0);
        }
        if matches!(message, WM_LBUTTONUP | WM_CONTEXTMENU) {
            let action = match message {
                WM_LBUTTONUP => TASKBAR_PROCESS_MESSAGE,
                WM_CONTEXTMENU => TASKBAR_MENU_MESSAGE,
                _ => unreachable!("two messages filtered above"),
            };
            // SAFETY: scalar messages carry no borrowed pointer.
            let _ = unsafe {
                PostMessageW(
                    Some(state.controller),
                    action,
                    WPARAM(if message == WM_LBUTTONUP { 2 } else { 0 }),
                    lp,
                )
            };
            return LRESULT(0);
        }
        if message == WM_PAINT {
            // SAFETY: matched paint lifetime; shared black brush is borrowed.
            unsafe {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &raw mut paint);
                FillRect(
                    dc,
                    &raw const paint.rcPaint,
                    HBRUSH(GetStockObject(windows::Win32::Graphics::Gdi::BLACK_BRUSH).0),
                );
                let _ = EndPaint(hwnd, &raw const paint);
            }
            return LRESULT(0);
        }
        if message == WM_NCDESTROY {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
        }
    }
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
