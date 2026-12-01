//! The color-keyed visual has holes in USER hit testing. A sibling input surface covers only
//! the owned monitor rectangle; nesting it inside the keyed visual would also make it pass through.
use super::{
    BeginPaint, COLORREF, CreateWindowExW, DestroyWindow, DpiContext, EndPaint, FillRect,
    GWLP_USERDATA, GetParent, GetStockObject, GetWindow, GetWindowLongPtrW, HBRUSH, HINSTANCE,
    HWND, IsWindow, IsWindowVisible, LPARAM, LRESULT, LWA_ALPHA, LWA_COLORKEY, PAINTSTRUCT,
    RegisterClassW, SWP_NOACTIVATE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowPos,
    ShowWindow, TaskbarDisplay, ViewState, WM_PAINT, WNDCLASSW, WPARAM, WS_CHILD, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, client_origin, failure, opacity, rect, view_proc, w,
};
use windows::Win32::{
    Graphics::Gdi::BLACK_BRUSH,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CS_DBLCLKS, GW_HWNDPREV, HWND_TOP, SW_HIDE, SWP_HIDEWINDOW, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW,
    },
};

// Alpha zero and color-keyed pixels pass input to the shell. One alpha step retains input while
// leaving the existing GDI visual untouched; the same policy is used by the optional ranking area.
const INPUT_ALPHA: u8 = 1;

impl TaskbarDisplay {
    /// The owned monitor's actual pointer target, including its transparent background.
    #[must_use]
    pub fn interaction_window(&self) -> HWND {
        self.input_window()
            // SAFETY: the unique state identity was checked by input_window.
            .filter(|window| unsafe { IsWindowVisible(*window).as_bool() })
            .unwrap_or(self.window)
    }

    pub(super) fn input_window(&self) -> Option<HWND> {
        owned_input(&self.state)
    }

    pub(super) fn sync_input(&self) -> Result<bool, String> {
        let _context = DpiContext::enter(self.dpi_context)?;
        // SAFETY: metadata only; an input surface must not outlive its usable visual.
        if !self.owns_window() || unsafe { GetParent(self.window).ok() } != Some(self.parent) {
            if let Some(window) = self.input_window() {
                unsafe {
                    let _ = ShowWindow(window, SW_HIDE);
                }
            }
            return Ok(false);
        }
        let transparent = opacity(&self.state.content.borrow())
            .1
            .contains(LWA_COLORKEY);
        if !transparent {
            let changed = self.input_window().is_some();
            self.destroy_input()?;
            return Ok(self.sync_pointer_order()? || changed);
        }
        let bounds = rect(self.window)?;
        if self
            .input_window()
            .is_some_and(|window| unsafe { GetParent(window).ok() } != Some(self.parent))
        {
            self.destroy_input()?;
        }
        let mut created = false;
        let input = if let Some(window) = self.input_window() {
            window
        } else {
            let origin = client_origin(self.parent, bounds.left, bounds.top)?;
            // SAFETY: static callback and class name live for this module's lifetime; the shared
            // boxed state remains owned until both native windows have been destroyed.
            let window = unsafe {
                let instance = HINSTANCE(
                    GetModuleHandleW(None)
                        .map_err(|error| failure("input module", error))?
                        .0,
                );
                let class = WNDCLASSW {
                    style: CS_DBLCLKS,
                    lpfnWndProc: Some(input_proc),
                    hInstance: instance,
                    lpszClassName: w!("TrafficMonitorRs.TaskbarInput.v1"),
                    ..Default::default()
                };
                RegisterClassW(&raw const class);
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_NOACTIVATE,
                    class.lpszClassName,
                    w!(""),
                    WS_CHILD,
                    origin.x,
                    origin.y,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    Some(self.parent),
                    None,
                    Some(instance),
                    Some((&raw const *self.state).cast()),
                )
            }
            .map_err(|error| failure("create taskbar input surface", error))?;
            self.state.input.set(window);
            created = true;
            window
        };
        // SAFETY: only the owned sibling is made minimally visible, with no color-key holes.
        unsafe { SetLayeredWindowAttributes(input, COLORREF(0), INPUT_ALPHA, LWA_ALPHA) }
            .map_err(|error| failure("taskbar input opacity", error))?;
        let visible = unsafe { IsWindowVisible(self.window).as_bool() };
        let changed = created
            || rect(input)? != bounds
            || unsafe { IsWindowVisible(input).as_bool() } != visible;
        if changed {
            let origin = client_origin(self.parent, bounds.left, bounds.top)?;
            // SAFETY: exactly the same monitor bounds/parent/context as the visual, above it in
            // sibling order. No unreserved taskbar region or foreign window is changed.
            unsafe {
                SetWindowPos(
                    input,
                    None,
                    origin.x,
                    origin.y,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOACTIVATE
                        | SWP_NOZORDER
                        | if visible {
                            SWP_SHOWWINDOW
                        } else {
                            SWP_HIDEWINDOW
                        },
                )
            }
            .map_err(|error| failure("position taskbar input surface", error))?;
        }
        Ok(self.sync_pointer_order()? || changed)
    }

    fn sync_pointer_order(&self) -> Result<bool, String> {
        // Keep only our reserved windows above legacy shell siblings, including the visual
        // beneath its input surface. Retaining this order avoids restacking every sample.
        let mut previous = None;
        let mut changed = false;
        for window in self
            .input_window()
            .into_iter()
            .chain(self.ranking_area())
            .chain(Some(self.window))
        {
            // SAFETY: each handle is owned and the visual/parent identity was checked by sync_input.
            if unsafe { GetWindow(window, GW_HWNDPREV).ok() } != previous {
                unsafe {
                    SetWindowPos(
                        window,
                        Some(previous.unwrap_or(HWND_TOP)),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )
                }
                .map_err(|error| failure("order taskbar pointer targets", error))?;
                changed = true;
            }
            previous = Some(window);
        }
        Ok(changed)
    }

    pub(super) fn destroy_input(&self) -> Result<(), String> {
        if let Some(window) = self.input_window() {
            // SAFETY: state identity proves ownership, including after external reparenting.
            unsafe { DestroyWindow(window) }
                .map_err(|error| failure("destroy taskbar input surface", error))?;
        }
        self.state.input.set(HWND::default());
        Ok(())
    }
}

fn owned_input(state: &ViewState) -> Option<HWND> {
    let window = state.input.get();
    // SAFETY: only scalar HWND metadata is read; recycled handles with another state are ignored.
    unsafe {
        (IsWindow(Some(window)).as_bool()
            && GetWindowLongPtrW(window, GWLP_USERDATA) == (&raw const *state) as isize)
            .then_some(window)
    }
}

pub(super) fn view_destroyed(state: &ViewState, window: HWND) {
    if window == state.input.get() {
        state.input.set(HWND::default());
    } else if let Some(input) = owned_input(state) {
        // SAFETY: a destroyed/reparented visual must not leave a live input-only strip behind.
        unsafe {
            let _ = ShowWindow(input, SW_HIDE);
        }
    }
}

unsafe extern "system" fn input_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_PAINT {
        // SAFETY: this paint/DC lifetime is synchronous and the stock brush is borrowed.
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &raw mut paint);
            FillRect(
                dc,
                &raw const paint.rcPaint,
                HBRUSH(GetStockObject(BLACK_BRUSH).0),
            );
            let _ = EndPaint(hwnd, &raw const paint);
        }
        return LRESULT(0);
    }
    // SAFETY: same stable state and client geometry as the visual. Its existing mouse dispatcher
    // retains process-row clicks, host double-clicks and asynchronous context-menu ownership.
    unsafe { view_proc(hwnd, message, wp, lp) }
}
