//! Several standard STATICs share one below-children composition target.
use super::{Renderer, Snapshot, StatusLabel};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, InvalidateRect, MapWindowPoints,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GWL_STYLE, GetClientRect, GetPropW, GetWindowLongPtrW, GetWindowRect,
                IsWindowVisible, RemovePropW, SetPropW, SetWindowLongPtrW, WM_NCDESTROY, WM_PAINT,
                WM_SIZE, WM_SYSCOLORCHANGE, WM_THEMECHANGED, WS_CLIPCHILDREN, WS_VISIBLE,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

const SUBCLASS_ID: usize = 0x544d_4341;
const PROPERTY: PCWSTR = w!("TrafficMonitor.rs.StatusCanvas");
#[cfg(test)]
mod adoption_tests;
#[cfg(test)]
mod occlusion_tests;
#[cfg(test)]
mod tests;

pub struct StatusCanvas {
    state: Rc<State>,
    release_on_drop: bool,
}
pub(super) struct State {
    pub(super) hwnd: HWND,
    alive: Cell<bool>,
    labels: RefCell<Vec<Rc<StatusLabel>>>,
    window_owned: Cell<bool>,
    added_clip_children: bool,
    overlays_children: Cell<bool>,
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
    pub(super) palette: Option<super::adopt::Palette>,
    pub(super) clips: Option<Vec<RECT>>,
}
impl StatusCanvas {
    /// Own a shared text layer without changing the parent's native rendering style.
    /// # Errors
    /// Returns the same-thread DPI or subclass-installation failure.
    /// # Panics
    /// Asserts that the fixed Win32 style constant fits the native style field.
    pub fn create(parent: HWND) -> Result<Self> {
        let _context = crate::native_ui_dpi::enter(parent)?;
        if lookup(parent).is_some() {
            return Err(Error::new(
                E_INVALIDARG,
                "parent already has a status canvas",
            ));
        }
        let mut renderer = Renderer::new();
        renderer.surface = crate::rendering::composition::Surface::below_children();
        // SAFETY: same-thread style query before installing this parent's owned subclass.
        let style = unsafe { GetWindowLongPtrW(parent, GWL_STYLE) };
        let clip = isize::try_from(WS_CLIPCHILDREN.0).unwrap();
        let state = Rc::new(State {
            hwnd: parent,
            alive: Cell::new(true),
            labels: RefCell::default(),
            window_owned: Cell::new(false),
            added_clip_children: style & clip == 0,
            overlays_children: Cell::new(false),
            renderer: RefCell::new(renderer),
            last: RefCell::default(),
        });
        let owner = Self {
            state,
            release_on_drop: true,
        };
        // SAFETY: the owner retains the stable Rc allocation until subclass removal or HWND exit.
        unsafe {
            SetWindowSubclass(
                parent,
                Some(procedure),
                SUBCLASS_ID,
                Rc::as_ptr(&owner.state) as usize,
            )
            .ok()?;
            SetPropW(
                parent,
                PROPERTY,
                Some(HANDLE(Rc::as_ptr(&owner.state).cast_mut().cast())),
            )?;
            SetWindowLongPtrW(parent, GWL_STYLE, style | clip);
        }
        Ok(owner)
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
        self.state.labels.borrow_mut().push(label);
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
        if !self.release_on_drop {
            return;
        }
        if self.state.alive.replace(false) {
            // SAFETY: stop callbacks before releasing the Rc and destroying our label owners.
            unsafe {
                let _ = RemoveWindowSubclass(self.state.hwnd, Some(procedure), SUBCLASS_ID);
                let _ = RemovePropW(self.state.hwnd, PROPERTY);
                if self.state.added_clip_children {
                    let style = GetWindowLongPtrW(self.state.hwnd, GWL_STYLE);
                    SetWindowLongPtrW(
                        self.state.hwnd,
                        GWL_STYLE,
                        style & !isize::try_from(WS_CLIPCHILDREN.0).unwrap(),
                    );
                }
            }
        }
        self.state.renderer.borrow_mut().detach();
        drop(self.state.labels.take());
    }
}
impl State {
    fn scene(&self) -> Result<Scene> {
        let mut client = RECT::default();
        // SAFETY: same-thread retained parent and initialized geometry outputs.
        unsafe {
            GetClientRect(self.hwnd, &raw mut client)?;
        }
        let labels = self.labels.borrow().clone();
        let managed: Vec<_> = labels
            .iter()
            .filter(|label| label.state.alive.get())
            .map(|label| label.hwnd)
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
                let (clips, z_index) =
                    super::adopt::visible_fragments(label.hwnd, self.hwnd, bounds, &managed)?;
                rows.push((
                    z_index,
                    Row {
                        snapshot: super::adopt::snapshot_for_canvas(&label)?,
                        bounds,
                        palette: if label.original_exstyle.is_some() {
                            super::adopt::palette(label.hwnd)?
                        } else {
                            None
                        },
                        clips: Some(clips),
                    },
                ));
            }
        }
        rows.sort_by_key(|(z_index, _)| std::cmp::Reverse(*z_index));
        // SAFETY: scalar DPI/system-color queries retain no native or Rust borrows.
        Ok(unsafe {
            Scene {
                size: (
                    u32::try_from(client.right.max(0)).unwrap(),
                    u32::try_from(client.bottom.max(0)).unwrap(),
                ),
                dpi: GetDpiForWindow(self.hwnd).max(96),
                colors: (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)),
                rows: rows.into_iter().map(|(_, row)| row).collect(),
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
                let _ = RemovePropW(hwnd, PROPERTY);
            }
            let window_owned = state.window_owned.get();
            // SAFETY: the native retained Rc keeps state live through all parent/font callbacks.
            let result = unsafe { DefSubclassProc(hwnd, message, wp, lp) };
            if window_owned {
                // SAFETY: exactly balances the into_raw in install_dialog_labels; callback was removed.
                unsafe {
                    drop(Rc::from_raw(data as *const State));
                }
            }
            return result;
        }
        _ => {}
    }
    // SAFETY: retain the parent's ordinary background/native-control painting and message behavior.
    unsafe { DefSubclassProc(hwnd, message, wp, lp) }
}

fn lookup(hwnd: HWND) -> Option<Rc<State>> {
    // SAFETY: the private property exists only while the same-thread owner or native retained Rc
    // keeps this allocation live; GetPropW does not dispatch user callbacks.
    unsafe {
        let pointer = GetPropW(hwnd, PROPERTY).0.cast::<State>();
        if pointer.is_null() {
            return None;
        }
        Rc::increment_strong_count(pointer);
        Some(Rc::from_raw(pointer))
    }
}

/// Adopt ordinary existing STATIC labels into one shared canvas per direct parent.
/// # Errors
/// Returns a native enumeration, subclass or label-adoption failure.
pub fn install_dialog_labels(parent: HWND) -> Result<()> {
    let labels = super::adopt::candidates(parent);
    for label in labels {
        // SAFETY: enumeration returned a live same-thread child; its direct parent owns its HWND.
        let direct = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(label)? };
        let state = if let Some(state) = lookup(direct) {
            state
        } else {
            let mut owner = StatusCanvas::create(direct)?;
            let state = Rc::clone(&owner.state);
            state.window_owned.set(true);
            // One strong reference belongs to the native parent until WM_NCDESTROY.
            let _ = Rc::into_raw(Rc::clone(&state));
            owner.release_on_drop = false;
            state
        };
        let label = Rc::new(StatusLabel::adopt(label, Rc::downgrade(&state))?);
        if !state.overlays_children.replace(true) {
            // Native group boxes are child HWNDs too. Draw labels above them, while clipping
            // out actual higher siblings in each frozen row. Keep one target for the whole parent.
            state.renderer.borrow_mut().surface = crate::rendering::composition::Surface::new();
        }
        state.labels.borrow_mut().push(label);
        state.last.replace(None);
        // SAFETY: defer presentation until all colors/fonts and label owners have been published.
        unsafe {
            InvalidateRect(Some(direct), None, false).ok()?;
        }
    }
    Ok(())
}
