//! Wrapped DirectWrite status text hosted by a standard STATIC HWND.
#![allow(
    unsafe_code,
    reason = "owned STATIC subclass, borrowed native font metadata and GPU resources"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::cell::{Cell, RefCell};
use std::rc::Weak;
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_GUI_FONT, EndPaint, GetObjectW,
            GetStockObject, GetSysColor, HFONT, InvalidateRect, LOGFONTW, PAINTSTRUCT,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GWL_STYLE, GetClientRect, GetPropW,
                GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, IsWindowVisible,
                RemovePropW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_NOZORDER, SendMessageW, SetPropW, SetWindowPos, WM_ERASEBKGND, WM_GETFONT,
                WM_NCDESTROY, WM_PAINT, WM_SETFONT, WM_SETREDRAW, WM_SETTEXT, WM_SIZE, WS_CHILD,
                WS_EX_NOREDIRECTIONBITMAP, WS_VISIBLE,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};
mod adopt;
mod canvas;
mod render;
pub use canvas::StatusCanvas;
pub use canvas::install_dialog_labels;
use render::Renderer;
#[cfg(test)]
mod tests;

const PROPERTY: PCWSTR = w!("TrafficMonitor.rs.DirectWriteStatus");

pub struct StatusLabel {
    hwnd: HWND,
    state: Box<State>,
    original_exstyle: Option<isize>,
}
struct State {
    alive: Cell<bool>,
    colors: Cell<(u32, u32)>,
    renderer: RefCell<Renderer>,
    canvas: Option<Weak<canvas::State>>,
}
#[derive(Clone, PartialEq)]
struct Snapshot {
    text: String,
    font: LOGFONTW,
    dpi: u32,
    prefix: Option<bool>,
    native_static: bool,
}

/// Identify labels whose STATIC drawing has an owned DirectWrite replacement.
#[must_use]
pub fn is_installed(hwnd: HWND) -> bool {
    // SAFETY: read-only private marker lookup; no property pointer is dereferenced.
    !unsafe { GetPropW(hwnd, PROPERTY) }.is_invalid()
}
impl StatusLabel {
    /// Retain the standard STATIC class, text/font messages and accessible name.
    /// # Errors
    /// Returns a window, subclass or marker-installation error.
    pub fn create(parent: HWND, id: u16, text: &str) -> Result<Self> {
        Self::create_inner(parent, id, text, None, (0, 0, 1, 1))
    }
    fn create_inner(
        parent: HWND,
        id: u16,
        text: &str,
        canvas: Option<Weak<canvas::State>>,
        bounds: (i32, i32, i32, i32),
    ) -> Result<Self> {
        let _context = crate::native_ui_dpi::enter(parent)?;
        let text: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
        // SAFETY: these are borrowed Windows system colors, not owned brushes.
        let colors = unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) };
        let shared_canvas = canvas.is_some();
        let state = Box::new(State {
            alive: Cell::new(true),
            colors: Cell::new(colors),
            renderer: RefCell::new(Renderer::new()),
            canvas,
        });
        // SAFETY: standard class and synchronous copied title; parent/owner share this UI thread.
        let hwnd = unsafe {
            if shared_canvas {
                crate::native_ui_dpi::create_window(
                    WS_EX_NOREDIRECTIONBITMAP,
                    w!("STATIC"),
                    PCWSTR(text.as_ptr()),
                    WS_CHILD | WS_VISIBLE,
                    bounds.0,
                    bounds.1,
                    bounds.2,
                    bounds.3,
                    Some(parent),
                    Some(HMENU(usize::from(id) as *mut _)),
                    None,
                    None,
                )?
            } else {
                CreateWindowExW(
                    WS_EX_NOREDIRECTIONBITMAP,
                    w!("STATIC"),
                    PCWSTR(text.as_ptr()),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1,
                    1,
                    Some(parent),
                    Some(HMENU(usize::from(id) as *mut _)),
                    None,
                    None,
                )?
            }
        };
        let owner = Self {
            hwnd,
            state,
            original_exstyle: None,
        };
        // SAFETY: the owner retains its stable Box until the HWND and subclass have been removed.
        unsafe {
            SetWindowSubclass(hwnd, Some(procedure), 1, (&raw const *owner.state) as usize).ok()?;
            SetPropW(
                hwnd,
                PROPERTY,
                Some(HANDLE((&raw const *owner.state).cast_mut().cast())),
            )?;
        }
        Ok(owner)
    }
    #[must_use]
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
    /// # Errors
    /// Returns a native invalidation or graphics error.
    pub fn set_colors(&self, background: u32, foreground: u32) -> Result<()> {
        self.state.colors.set((background, foreground));
        // SAFETY: owned HWND; no borrowed model data is retained by invalidation.
        unsafe {
            InvalidateRect(Some(self.hwnd), None, false).ok()?;
        }
        // SAFETY: read-only query to the retained same-thread child.
        if unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            self.prepare_frame()?;
        }
        Ok(())
    }
    /// Measure the same font and wrapping layout used for the GPU frame, in physical pixels.
    /// # Errors
    /// Returns a font-metadata, DPI or DirectWrite error.
    pub fn measure_height(&self, width: i32) -> Result<i32> {
        let _context = crate::native_ui_dpi::enter(self.hwnd)?;
        let snapshot = snapshot(self.hwnd)?;
        self.state
            .renderer
            .borrow_mut()
            .measure(&snapshot, width.max(1))
    }
    /// Prepare the status frame before showing its parent.
    /// # Errors
    /// Returns a native or graphics failure.
    pub fn prepare_frame(&self) -> Result<()> {
        self.state.present(self.hwnd)
    }
}
impl Drop for StatusLabel {
    fn drop(&mut self) {
        self.state.renderer.borrow_mut().detach();
        if self.state.alive.get() {
            if let Some(style) = self.original_exstyle {
                // SAFETY: adopted controls belong to their parent, not this owner. Stop callbacks
                // before freeing state and restore native rendering if detached while still live.
                unsafe {
                    let _ = RemovePropW(self.hwnd, PROPERTY);
                    let _ = RemoveWindowSubclass(self.hwnd, Some(procedure), 1);
                    windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        self.hwnd,
                        windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE,
                        style,
                    );
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    let _ = crate::native_metric_label::install(self.hwnd);
                    let _ = InvalidateRect(Some(self.hwnd), None, true);
                }
                return;
            }
            // SAFETY: the owner retains the Box until native destruction finishes. This also
            // cleans up partial subclass/marker installation failures during create().
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
fn snapshot(hwnd: HWND) -> Result<Snapshot> {
    // SAFETY: the UI thread owns the HWND and borrowed HFONT; initialized outputs are exact-sized.
    unsafe {
        let mut text = vec![0; usize::try_from(GetWindowTextLengthW(hwnd)).unwrap_or(0) + 1];
        let count = usize::try_from(GetWindowTextW(hwnd, &mut text)).unwrap_or(0);
        text.truncate(count);
        let font = HFONT(SendMessageW(hwnd, WM_GETFONT, None, None).0 as *mut _);
        let font = if font.is_invalid() {
            GetStockObject(DEFAULT_GUI_FONT)
        } else {
            font.into()
        };
        let mut description = LOGFONTW::default();
        if GetObjectW(
            font,
            i32::try_from(size_of::<LOGFONTW>()).unwrap(),
            Some((&raw mut description).cast()),
        ) == 0
        {
            return Err(Error::from_thread());
        }
        if description.lfHeight == 0 {
            let mut default = LOGFONTW::default();
            if GetObjectW(
                GetStockObject(DEFAULT_GUI_FONT),
                i32::try_from(size_of::<LOGFONTW>()).unwrap(),
                Some((&raw mut default).cast()),
            ) == 0
            {
                return Err(Error::from_thread());
            }
            description.lfHeight = default.lfHeight;
        }
        Ok(Snapshot {
            text: String::from_utf16_lossy(&text),
            font: description,
            dpi: GetDpiForWindow(hwnd).max(96),
            prefix: None,
            native_static: false,
        })
    }
}
impl State {
    fn invalidate(&self, hwnd: HWND) {
        let target = self
            .canvas
            .as_ref()
            .and_then(Weak::upgrade)
            .map_or(hwnd, |canvas| canvas.hwnd);
        // SAFETY: the label/group owners retain the same-thread target HWND.
        unsafe {
            let _ = InvalidateRect(Some(target), None, false);
        }
    }
    fn present(&self, hwnd: HWND) -> Result<()> {
        if let Some(canvas) = self.canvas.as_ref().and_then(Weak::upgrade) {
            return canvas.present();
        }
        let _context = crate::native_ui_dpi::enter(hwnd)?;
        let snapshot = snapshot(hwnd)?;
        let mut bounds = RECT::default();
        // SAFETY: the context matches the retained HWND; RECT output is initialized.
        unsafe {
            GetClientRect(hwnd, &raw mut bounds)?;
        }
        let size = (
            u32::try_from(bounds.right.max(0)).unwrap(),
            u32::try_from(bounds.bottom.max(0)).unwrap(),
        );
        // SAFETY: the HWND, frozen text/font metadata and palette outlive the synchronous submission.
        unsafe {
            self.renderer
                .borrow_mut()
                .present(hwnd, size, &snapshot, self.colors.get())
        }
    }
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the StatusLabel owner retains this Box through final native teardown.
    let state = unsafe { &*(data as *const State) };
    match message {
        WM_SETTEXT => {
            // SAFETY: the standard STATIC copies text synchronously. Disable its immediate GDI
            // drawing while preserving the exact visibility flag of hidden controls.
            unsafe {
                let incoming = PCWSTR(lp.0 as *const u16);
                if crate::native_metric_label::same_text(
                    hwnd,
                    if incoming.is_null() {
                        &[]
                    } else {
                        incoming.as_wide()
                    },
                ) {
                    return LRESULT(1);
                }
                let visible = GetWindowLongPtrW(hwnd, GWL_STYLE)
                    & isize::try_from(WS_VISIBLE.0).unwrap()
                    != 0;
                if visible {
                    DefSubclassProc(hwnd, WM_SETREDRAW, WPARAM(0), LPARAM(0));
                }
                let result = DefSubclassProc(hwnd, message, wp, lp);
                if visible {
                    DefSubclassProc(hwnd, WM_SETREDRAW, WPARAM(1), LPARAM(0));
                }
                state.invalidate(hwnd);
                return result;
            }
        }
        WM_SETFONT => {
            // SAFETY: the standard control retains a borrowed HFONT for WM_GETFONT; GPU text
            // copies its LOGFONT metadata at measurement/render time, never owning the handle.
            unsafe {
                let result = DefSubclassProc(hwnd, message, wp, LPARAM(0));
                state.invalidate(hwnd);
                return result;
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => {
            // SAFETY: resize invalidates this owned HWND without drawing or keeping pointers.
            state.invalidate(hwnd);
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SHOWWINDOW
        | windows::Win32::UI::WindowsAndMessaging::WM_ENABLE => {
            state.invalidate(hwnd);
        }
        windows::Win32::UI::WindowsAndMessaging::WM_UPDATEUISTATE
        | windows::Win32::UI::WindowsAndMessaging::WM_CHANGEUISTATE => {
            // SAFETY: let the standard STATIC retain accelerator/focus-cue policy before repaint.
            let result = unsafe { DefSubclassProc(hwnd, message, wp, lp) };
            state.invalidate(hwnd);
            return result;
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: native paint validation is always paired; pixels are submitted by composition.
            unsafe {
                BeginPaint(hwnd, &raw mut paint);
            }
            // SAFETY: visibility query to this retained callback HWND only.
            let result = if unsafe { IsWindowVisible(hwnd) }.as_bool() {
                state.present(hwnd)
            } else {
                Ok(())
            };
            // SAFETY: complete BeginPaint even when graphics initialization fails.
            unsafe {
                let _ = EndPaint(hwnd, &raw const paint);
            }
            if let Err(error) = result {
                tracing::warn!(%error,"DirectWrite status frame failed");
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            state.alive.set(false);
            state.renderer.borrow_mut().detach();
            // SAFETY: remove native access to the Box before the owner can release it.
            unsafe {
                let _ = RemovePropW(hwnd, PROPERTY);
                let _ = RemoveWindowSubclass(hwnd, Some(procedure), id);
            }
        }
        _ => {}
    }
    // SAFETY: preserve standard STATIC behavior for text/font/accessibility and all other messages.
    unsafe { DefSubclassProc(hwnd, message, wp, lp) }
}
