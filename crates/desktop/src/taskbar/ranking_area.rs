//! Transparent composition child for the reserved ranking entry, with rectangular input.
use super::{
    DpiContext, TASKBAR_MENU_MESSAGE, TASKBAR_PROCESS_MESSAGE, client_origin, failure,
    set_client_cursor,
};
use crate::rendering::composition::Surface;
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT},
    UI::{
        HiDpi::{GetDpiForWindow, GetWindowDpiAwarenessContext},
        WindowsAndMessaging::{
            CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow,
            GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, IsWindow, PostMessageW,
            RegisterClassW, SW_SHOWNOACTIVATE, SetWindowLongPtrW, ShowWindow, WM_CONTEXTMENU,
            WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WNDCLASSW,
            WS_CHILD, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TRANSPARENT,
        },
    },
};
use windows_strings::{PCWSTR, w};

const AREA_CLASS: PCWSTR = w!("TrafficMonitorRs.RankingArea.v1");
struct State {
    controller: HWND,
    surface: RefCell<Surface>,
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
        let state = Box::new(State {
            controller,
            surface: RefCell::new(Surface::new()),
        });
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
                // Alpha=0 reveals the parent's GDI backdrop, which must remain paintable here.
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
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
        area.present()?;
        // SAFETY: only this owned composition child is shown, without activating its shell parent.
        unsafe {
            if show {
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            }
        }
        Ok(area)
    }
    pub(super) fn present(&self) -> Result<(), String> {
        self.state.present(self.window)
    }
    pub(super) fn valid(&self) -> bool {
        self.state.surface.borrow().is_valid()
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
                    if message == WM_LBUTTONUP {
                        LPARAM(hwnd.0 as isize)
                    } else {
                        lp
                    },
                )
            };
            return LRESULT(0);
        }
        if message == WM_PAINT {
            // SAFETY: paint validation is paired; pixels belong to the retained GPU surface.
            unsafe {
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(hwnd, &raw mut paint);
                if !state.surface.borrow().is_valid()
                    && let Err(error) = state.present(hwnd)
                {
                    log::error!(error:% = error; "ranking entry composition recovery failed");
                }
                let _ = EndPaint(hwnd, &raw const paint);
            }
            return LRESULT(0);
        }
        if message == WM_NCDESTROY {
            state.surface.borrow_mut().detach();
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
        }
    }
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

impl State {
    fn present(&self, hwnd: HWND) -> Result<(), String> {
        // SAFETY: the boxed owner retains this child and all GPU resources on its window thread.
        unsafe {
            let _context = DpiContext::enter(GetWindowDpiAwarenessContext(hwnd))?;
            let mut rect = RECT::default();
            GetClientRect(hwnd, &raw mut rect).map_err(|e| failure("ranking entry bounds", e))?;
            self.surface
                .borrow_mut()
                .render(
                    hwnd,
                    (
                        u32::try_from(rect.right.max(0)).unwrap(),
                        u32::try_from(rect.bottom.max(0)).unwrap(),
                    ),
                    GetDpiForWindow(hwnd),
                    255,
                    |canvas, _| {
                        canvas.clear(windows_canvas::ColorF::TRANSPARENT);
                        Ok(())
                    },
                )
                .map_err(|e| failure("present ranking entry", e))
        }
    }
}
