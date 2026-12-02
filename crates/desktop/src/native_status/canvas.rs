//! Several standard STATICs share one below-children composition target.
use super::{Renderer, Snapshot, StatusLabel, snapshot};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, InvalidateRect, MapWindowPoints,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, IsWindowVisible,
                WM_NCDESTROY, WM_PAINT, WM_SIZE, WM_SYSCOLORCHANGE, WM_THEMECHANGED, WS_VISIBLE,
            },
        },
    },
    core::Result,
};

const SUBCLASS_ID: usize = 0x544d_4341;
#[cfg(test)]
mod tests;

pub struct StatusCanvas {
    state: Rc<State>,
    labels: RefCell<Vec<Rc<StatusLabel>>>,
}
pub(super) struct State {
    pub(super) hwnd: HWND,
    alive: Cell<bool>,
    labels: RefCell<Vec<Weak<StatusLabel>>>,
    renderer: RefCell<Renderer>,
    last: RefCell<Option<Scene>>,
}
#[derive(Clone, PartialEq)]
pub(super) struct Scene {
    pub(super) size: (u32, u32),
    pub(super) dpi: u32,
    pub(super) colors: (u32, u32),
    pub(super) rows: Vec<Row>,
}
#[derive(Clone, PartialEq)]
pub(super) struct Row {
    pub(super) snapshot: Snapshot,
    pub(super) bounds: RECT,
}
impl StatusCanvas {
    /// Own a shared text layer without changing the parent's native rendering style.
    /// # Errors
    /// Returns the same-thread DPI or subclass-installation failure.
    pub fn create(parent: HWND) -> Result<Self> {
        let _context = crate::native_ui_dpi::enter(parent)?;
        let mut renderer = Renderer::new();
        renderer.surface = crate::rendering::composition::Surface::below_children();
        let state = Rc::new(State {
            hwnd: parent,
            alive: Cell::new(true),
            labels: RefCell::default(),
            renderer: RefCell::new(renderer),
            last: RefCell::default(),
        });
        // SAFETY: the owner retains the stable Rc allocation until subclass removal or HWND exit.
        unsafe {
            SetWindowSubclass(
                parent,
                Some(procedure),
                SUBCLASS_ID,
                Rc::as_ptr(&state) as usize,
            )
            .ok()?;
        }
        Ok(Self {
            state,
            labels: RefCell::default(),
        })
    }
    /// Create a directly parented STATIC with DIP bounds; its text remains available to Win32.
    /// # Errors
    /// Returns the native label-creation or positioning failure.
    pub fn create_label(&self, id: u16, text: &str, bounds: (i32, i32, i32, i32)) -> Result<HWND> {
        let label = Rc::new(StatusLabel::create_inner(
            self.state.hwnd,
            id,
            text,
            Some(Rc::downgrade(&self.state)),
            bounds,
        )?);
        let hwnd = label.hwnd;
        self.state.labels.borrow_mut().push(Rc::downgrade(&label));
        self.labels.borrow_mut().push(label);
        self.state.last.replace(None);
        // SAFETY: schedule, rather than synchronously draw, this retained parent's new scene.
        unsafe {
            InvalidateRect(Some(self.state.hwnd), None, false).ok()?;
        }
        Ok(hwnd)
    }
    /// Prepare visible labels before showing their parent. All-hidden groups stay GPU-free.
    /// # Errors
    /// Returns native geometry/font or graphics errors.
    pub fn prepare_frame(&self) -> Result<()> {
        self.state.present()
    }
}
impl Drop for StatusCanvas {
    fn drop(&mut self) {
        if self.state.alive.replace(false) {
            // SAFETY: stop callbacks before releasing the Rc and destroying our label owners.
            unsafe {
                let _ = RemoveWindowSubclass(self.state.hwnd, Some(procedure), SUBCLASS_ID);
            }
        }
        self.state.renderer.borrow_mut().detach();
        self.labels.get_mut().clear();
    }
}
impl State {
    fn scene(&self) -> Result<Scene> {
        let mut client = RECT::default();
        // SAFETY: same-thread retained parent and initialized geometry outputs.
        unsafe {
            GetClientRect(self.hwnd, &raw mut client)?;
        }
        let labels: Vec<_> = self
            .labels
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        let mut rows = Vec::new();
        for label in labels {
            if !label.state.alive.get() {
                continue;
            }
            // Check the child's own flag so explicit preparation works while its parent is hidden.
            // SAFETY: each upgraded label owner retains its live direct child throughout this snapshot.
            unsafe {
                if GetWindowLongPtrW(label.hwnd, GWL_STYLE) & isize::try_from(WS_VISIBLE.0).unwrap()
                    == 0
                {
                    continue;
                }
                let mut bounds = RECT::default();
                GetWindowRect(label.hwnd, &raw mut bounds)?;
                let mut points = [
                    POINT {
                        x: bounds.left,
                        y: bounds.top,
                    },
                    POINT {
                        x: bounds.right,
                        y: bounds.bottom,
                    },
                ];
                MapWindowPoints(None, Some(self.hwnd), &mut points);
                bounds = RECT {
                    left: points[0].x,
                    top: points[0].y,
                    right: points[1].x,
                    bottom: points[1].y,
                };
                rows.push(Row {
                    snapshot: snapshot(label.hwnd)?,
                    bounds,
                });
            }
        }
        // SAFETY: scalar DPI/system-color queries retain no native or Rust borrows.
        Ok(unsafe {
            Scene {
                size: (
                    u32::try_from(client.right.max(0)).unwrap(),
                    u32::try_from(client.bottom.max(0)).unwrap(),
                ),
                dpi: GetDpiForWindow(self.hwnd).max(96),
                colors: (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)),
                rows,
            }
        })
    }
    pub(super) fn present(&self) -> Result<()> {
        if !self.alive.get() {
            return Ok(());
        }
        let _context = crate::native_ui_dpi::enter(self.hwnd)?;
        let scene = self.scene()?;
        if scene.rows.is_empty() {
            self.renderer.borrow_mut().detach();
            self.last.replace(None);
            return Ok(());
        }
        if self.last.borrow().as_ref() == Some(&scene) && self.renderer.borrow().surface.is_valid()
        {
            return Ok(());
        }
        // SAFETY: this frozen scene and the owned parent remain live through submission/retry.
        unsafe {
            self.renderer
                .borrow_mut()
                .present_scene(self.hwnd, &scene)?;
        }
        self.last.replace(Some(scene));
        Ok(())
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
    // SAFETY: StatusCanvas retains this stable Rc allocation until removal or final native exit.
    let state = unsafe { &*(data as *const State) };
    match message {
        WM_PAINT => {
            // SAFETY: read-only visibility query on this same-thread callback HWND.
            if unsafe { IsWindowVisible(hwnd) }.as_bool()
                && let Err(error) = state.present()
            {
                tracing::warn!(%error, "native text canvas frame failed");
            }
        }
        WM_SIZE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
            // SAFETY: native paint is deferred until geometry/palette changes have completed.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_NCDESTROY => {
            state.alive.set(false);
            state.renderer.borrow_mut().detach();
            // SAFETY: remove native access before the Rust owner can release the stable state.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(procedure), id);
            }
        }
        _ => {}
    }
    // SAFETY: retain the parent's ordinary background/native-control painting and message behavior.
    unsafe { DefSubclassProc(hwnd, message, wp, lp) }
}
