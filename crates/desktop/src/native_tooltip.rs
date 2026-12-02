//! Nonactivating fallback ranking tooltip, measured and drawn by the shared GPU backend.
#![allow(
    unsafe_code,
    reason = "same-thread owned HWND, accessibility and composition lifetime"
)]
#![deny(unsafe_op_in_unsafe_fn)]

mod render;
#[cfg(test)]
mod tests;

use crate::rendering::Apartment;
use render::{Renderer, Snapshot};
use std::cell::{Cell, RefCell};
use windows::{
    Win32::{
        Foundation::{
            E_INVALIDARG, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM,
        },
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ValidateRect,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            LibraryLoader::GetModuleHandleW,
            Variant::VARIANT,
        },
        UI::{
            Accessibility::{
                CLSID_AccPropServices, IAccPropServices, NotifyWinEvent, PROPID_ACC_ROLE,
                ROLE_SYSTEM_TOOLTIP,
            },
            WindowsAndMessaging::{
                CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, EVENT_OBJECT_HIDE,
                EVENT_OBJECT_SHOW, GWLP_USERDATA, GetWindowLongPtrW, GetWindowRect, HTTRANSPARENT,
                HWND_TOPMOST, MA_NOACTIVATE, OBJID_CLIENT, RegisterClassW, SET_WINDOW_POS_FLAGS,
                SW_HIDE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW,
                SetWindowPos, SetWindowTextW, ShowWindow, WM_ERASEBKGND, WM_MOUSEACTIVATE,
                WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE,
                WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

/// Identifies this application's GPU tips when avoiding other hover windows.
pub const CLASS_NAME: PCWSTR = w!("TrafficMonitor.rs.CompositionTip");
const HOVER_DELAY_MS: u64 = 500;
const MAX_TEXT_UTF16_UNITS: usize = 499;
const CLIENT_OBJECT_ID: u32 = OBJID_CLIENT.0.cast_unsigned();

/// Retains one fallback tip on its creating UI thread. The owner must belong to that thread.
pub struct NativeTip {
    state: Box<State>,
    hovering: Option<(HWND, u64)>,
    snapshot: Option<Snapshot>,
    size: (i32, i32),
    active: bool,
}
struct State {
    hwnd: Cell<HWND>,
    renderer: RefCell<Renderer>,
    accessibility: IAccPropServices,
    // COM interfaces above must be dropped before the apartment guard.
    _apartment: Apartment,
}

impl NativeTip {
    /// # Errors
    /// Returns a window, accessibility or DirectWrite initialization error.
    pub fn create(parent: HWND) -> Result<Self> {
        let apartment = Apartment::new()?;
        // SAFETY: interfaces remain on this thread and precede their apartment guard in Drop.
        let accessibility =
            unsafe { CoCreateInstance(&CLSID_AccPropServices, None, CLSCTX_INPROC_SERVER)? };
        let state = Box::new(State {
            hwnd: Cell::new(HWND::default()),
            renderer: RefCell::new(Renderer::new()?),
            accessibility,
            _apartment: apartment,
        });
        let tip = Self {
            state,
            hovering: None,
            snapshot: None,
            size: (0, 0),
            active: false,
        };
        // SAFETY: registered procedure retains no pointer beyond this stable Box's owned HWND.
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            if RegisterClassW(&raw const class) == 0 {
                let error = windows::core::Error::from_thread();
                if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                    return Err(error);
                }
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                CLASS_NAME,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance.into()),
                Some((&raw const *tip.state).cast()),
            )?;
            // The standard HWND accessible client supplies its name from WM_GETTEXT.
            // Annotate its role rather than replacing the system accessibility provider.
            tip.state.accessibility.SetHwndProp(
                hwnd,
                CLIENT_OBJECT_ID,
                0,
                PROPID_ACC_ROLE,
                &VARIANT::from(ROLE_SYSTEM_TOOLTIP.cast_signed()),
            )?;
        }
        Ok(tip)
    }

    pub fn hide(&mut self) {
        self.hovering = None;
        if self.active && !self.state.hwnd.get().is_invalid() {
            // SAFETY: the callback clears hwnd if its owner destroys the popup first.
            unsafe {
                let _ = ShowWindow(self.state.hwnd.get(), SW_HIDE);
                NotifyWinEvent(EVENT_OBJECT_HIDE, self.state.hwnd.get(), OBJID_CLIENT.0, 0);
            }
        }
        self.active = false;
    }

    /// Observe already sampled physical pointer coordinates without activating the tip.
    /// # Errors
    /// Returns a monitor, font, layout, GPU submission or window-positioning error.
    pub fn observe(
        &mut self,
        now: u64,
        anchor: Option<HWND>,
        point: POINT,
        text: &str,
    ) -> Result<()> {
        let Some(anchor) = anchor else {
            self.hide();
            return Ok(());
        };
        if self.state.hwnd.get().is_invalid() {
            return Ok(());
        }
        let since = match self.hovering {
            Some((old, since)) if old == anchor => since,
            _ => {
                self.hide();
                self.hovering = Some((anchor, now));
                now
            }
        };
        if now.saturating_sub(since) < HOVER_DELAY_MS {
            return Ok(());
        }
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>())
                .map_err(|_| Error::from_hresult(E_INVALIDARG))?,
            ..Default::default()
        };
        // SAFETY: anchor is a live same-thread window; all outputs are initialized locals.
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .ok()?;
        }
        let next = Snapshot::read(anchor, truncate_text(text), monitor.rcWork)?;
        if self.snapshot.as_ref() != Some(&next) || !self.state.renderer.borrow().is_valid() {
            // Freeze layout and palette; first submission completes before the popup is shown.
            self.size = self
                .state
                .renderer
                .borrow_mut()
                .present(self.state.hwnd.get(), &next)?;
            if self
                .snapshot
                .as_ref()
                .is_none_or(|old| old.text != next.text)
            {
                let wide: Vec<_> = next.text.encode_utf16().chain(Some(0)).collect();
                // SAFETY: SetWindowText copies the terminated input synchronously.
                unsafe {
                    SetWindowTextW(self.state.hwnd.get(), PCWSTR(wide.as_ptr()))?;
                }
            }
            self.snapshot = Some(next);
        }
        let (x, y) = crate::ranking_interactions::native_tooltip_position(
            (point.x, point.y),
            self.size,
            monitor.rcWork,
        );
        let hwnd = self.state.hwnd.get();
        let mut old = windows::Win32::Foundation::RECT::default();
        // SAFETY: the tip remains owned and nonactivating through this synchronous placement.
        unsafe {
            GetWindowRect(hwnd, &raw mut old)?;
            if !self.active
                || (
                    old.left,
                    old.top,
                    old.right - old.left,
                    old.bottom - old.top,
                ) != (x, y, self.size.0, self.size.1)
            {
                let show = if self.active {
                    SET_WINDOW_POS_FLAGS(0)
                } else {
                    SWP_SHOWWINDOW
                };
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    self.size.0,
                    self.size.1,
                    SWP_NOACTIVATE | SWP_NOOWNERZORDER | show,
                )?;
            }
            if !self.active {
                NotifyWinEvent(EVENT_OBJECT_SHOW, hwnd, OBJID_CLIENT.0, 0);
            }
        }
        self.active = true;
        Ok(())
    }
}

fn truncate_text(text: &str) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|ch| {
            units += ch.len_utf16();
            *ch != '\0' && units <= MAX_TEXT_UTF16_UNITS
        })
        .collect()
}

impl Drop for NativeTip {
    fn drop(&mut self) {
        let hwnd = self.state.hwnd.get();
        if !hwnd.is_invalid() {
            // SAFETY: the stable state outlives DestroyWindow and all synchronous callbacks.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: WM_NCCREATE receives the Box pointer held by NativeTip until after DestroyWindow.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            let state = &*create.lpCreateParams.cast::<State>();
            state.hwnd.set(hwnd);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        match message {
            WM_PAINT => {
                let _ = ValidateRect(Some(hwnd), None);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE.cast_signed() as isize),
            WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
            WM_NCDESTROY => {
                let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if let Some(state) = pointer.as_ref() {
                    state.renderer.borrow_mut().detach();
                    let _ = state.accessibility.ClearHwndProps(
                        hwnd,
                        CLIENT_OBJECT_ID,
                        0,
                        &[PROPID_ACC_ROLE],
                    );
                    state.hwnd.set(HWND::default());
                }
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
