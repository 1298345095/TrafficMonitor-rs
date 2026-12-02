//! Dedicated composition child for the native appearance editor, sharing the live taskbar scene.
use super::{Axis, DpiContext, Font, create_font, failure, measure, paint};
use crate::{
    display_settings::{DisplayContent, DisplaySettings},
    rendering::composition::Surface,
    taskbar_appearance::{GraphHistory, TaskbarFont},
};
use std::cell::{Cell, RefCell};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT},
        UI::HiDpi::GetWindowDpiAwarenessContext,
        UI::WindowsAndMessaging::{
            CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
            GetClientRect, GetWindowLongPtrW, HMENU, IDC_ARROW, IsWindow, IsWindowVisible,
            LoadCursorW, RegisterClassW, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
            SetWindowLongPtrW, SetWindowPos, WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY, WM_PAINT,
            WM_SIZE, WNDCLASSW, WS_CHILD, WS_DISABLED, WS_EX_NOREDIRECTIONBITMAP,
        },
    },
    core::{Result, w},
};
#[cfg(test)]
mod tests;
const CLASS: windows::core::PCWSTR = w!("TrafficMonitorRs.TaskbarPreview.v1");

/// Owns a noninteractive GPU child without reserving real taskbar space or sampling metrics.
pub struct AppearancePreview {
    hwnd: HWND,
    state: Box<State>,
}
struct State {
    content: RefCell<DisplayContent>,
    history: RefCell<GraphHistory>,
    dpi: Cell<u32>,
    renderer: RefCell<Renderer>,
}
struct Renderer {
    surface: Surface,
    font: Option<(TaskbarFont, Font)>,
}
impl Renderer {
    fn new() -> Self {
        Self {
            surface: Surface::new(),
            font: None,
        }
    }
    /// # Safety
    /// Retain the same-thread composition HWND through the complete update.
    unsafe fn render(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        dpi: u32,
        content: &DisplayContent,
        history: &GraphHistory,
    ) -> std::result::Result<(), String> {
        if size.0 == 0 || size.1 == 0 || !(48..=960).contains(&dpi) {
            return Err("invalid taskbar preview size or DPI".into());
        }
        let description = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        if self
            .font
            .as_ref()
            .is_none_or(|(old, _)| *old != description)
        {
            self.font = Some((description.clone(), create_font(&description)?));
        }
        let engine = &self
            .font
            .as_ref()
            .expect("preview text format initialized")
            .1
            .0;
        let height =
            i32::try_from(size.1).map_err(|_| "preview height exceeds Win32 coordinates")?;
        let width = i32::try_from(size.0).map_err(|_| "preview width exceeds Win32 coordinates")?;
        let layout = measure(engine, dpi, content, Axis::Horizontal, height)?;
        // SAFETY: caller retains the HWND and frozen inputs through device-loss recovery.
        unsafe {
            self.surface.render(hwnd, size, dpi, 255, |target, _| {
                paint::draw(
                    target,
                    RECT {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: height,
                    },
                    engine,
                    dpi,
                    layout,
                    content,
                    history,
                    true,
                )
            })
        }
        .map_err(|error| failure("render taskbar preview", error))
    }
}
impl AppearancePreview {
    /// Create a hidden child; `set_bounds` reveals it after assigning physical geometry.
    /// # Errors
    /// Returns a Win32 child-window creation failure.
    pub fn create(parent: HWND, id: u16) -> Result<Self> {
        let state = Box::new(State {
            content: RefCell::new(DisplaySettings::default().content(None)),
            history: RefCell::new(GraphHistory::default()),
            dpi: Cell::new(96),
            renderer: RefCell::new(Renderer::new()),
        });
        // SAFETY: the static class/procedure and shared cursor outlive this owned child.
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: CLASS,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: the stable Box remains live until after the child is destroyed.
        let hwnd = unsafe {
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                w!(""),
                WS_CHILD | WS_DISABLED,
                0,
                0,
                1,
                1,
                Some(parent),
                Some(HMENU(usize::from(id) as *mut _)),
                None,
                Some((&raw const *state).cast()),
            )?
        };
        Ok(Self { hwnd, state })
    }
    /// Set physical child bounds in its parent's `PMv2` coordinate space.
    /// # Errors
    /// Returns a native positioning failure.
    pub fn set_bounds(&self, bounds: RECT, dpi: u32) -> std::result::Result<(), String> {
        // SAFETY: match the retained child before interpreting physical coordinates, then restore.
        let _context = unsafe { DpiContext::enter(GetWindowDpiAwarenessContext(self.hwnd))? };
        self.state.dpi.set(dpi);
        // SAFETY: the caller and owned child use the same UI thread and physical coordinates.
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
            )
        }
        .map_err(|error| failure("preview layout", error))
    }
    /// Replace frozen inputs. Returns whether a frame was presented immediately.
    /// Hidden pages defer GPU work until shown.
    /// # Errors
    /// Returns a graphics or native-window failure.
    pub fn update(
        &self,
        content: DisplayContent,
        history: GraphHistory,
    ) -> std::result::Result<bool, String> {
        self.state.content.replace(content);
        self.state.history.replace(history);
        // SAFETY: invalidation retains no borrowed state; the child remains UI-thread-owned.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        // SAFETY: this is the retained child HWND, not an arbitrary external window.
        if unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            self.prepare_frame()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    /// Prepare the first frame before showing the parent editor.
    /// # Errors
    /// Returns a graphics or native-window failure.
    pub fn prepare_frame(&self) -> std::result::Result<(), String> {
        self.state.render(self.hwnd)
    }
}
impl Drop for AppearancePreview {
    fn drop(&mut self) {
        self.state.renderer.borrow_mut().surface.detach();
        // SAFETY: parent teardown may have destroyed the child; the Box is still alive here.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn render(&self, hwnd: HWND) -> std::result::Result<(), String> {
        // SAFETY: proactive updates can arrive outside this HWND's procedure/DPI context.
        let _context = unsafe { DpiContext::enter(GetWindowDpiAwarenessContext(hwnd))? };
        let mut bounds = RECT::default();
        // SAFETY: this initialized rectangle belongs to the callback's live owned HWND.
        unsafe { GetClientRect(hwnd, &raw mut bounds) }
            .map_err(|e| failure("preview bounds", e))?;
        // Never retain model borrows across graphics initialization or native calls.
        let content = self.content.borrow().clone();
        let history = self.history.borrow().clone();
        // SAFETY: the child and frozen inputs remain on this thread throughout presentation.
        unsafe {
            self.renderer.borrow_mut().render(
                hwnd,
                (
                    u32::try_from(bounds.right.max(0)).unwrap(),
                    u32::try_from(bounds.bottom.max(0)).unwrap(),
                ),
                self.dpi.get(),
                &content,
                &history,
            )
        }
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows supplies CREATESTRUCTW with the stable Box from create().
        unsafe {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    // SAFETY: the owner clears userdata during final teardown before dropping the Box.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        // SAFETY: the owner keeps this Box alive through the procedure.
        let state = unsafe { &*pointer };
        match message {
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => {
                // SAFETY: schedule a complete repaint after resizing.
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                // SAFETY: pair paint validation; pixels are submitted by composition.
                unsafe {
                    BeginPaint(hwnd, &raw mut paint);
                }
                // SAFETY: query only this retained child's visibility. Hidden pages keep no GPU chain.
                let result = if unsafe { IsWindowVisible(hwnd) }.as_bool() {
                    state.render(hwnd)
                } else {
                    Ok(())
                };
                // SAFETY: complete BeginPaint even when graphics fail.
                unsafe {
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                if let Err(error) = result {
                    tracing::warn!(%error,"taskbar appearance GPU preview failed");
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                state.renderer.borrow_mut().surface.detach();
                // SAFETY: stop callbacks from accessing the Box after destruction.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            _ => {}
        }
    }
    // SAFETY: forward unhandled native messages unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
