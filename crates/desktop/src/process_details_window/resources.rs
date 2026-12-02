//! DPI context, theme brushes, and font ownership for the native window.
use std::cell::{Cell, RefCell};
use traffic_monitor_rs::process_ranking::RankingColorMode;
use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        COLOR_WINDOW, COLOR_WINDOWTEXT, CreateSolidBrush, GetSysColor, GetSysColorBrush, HBRUSH,
        HFONT,
    },
    UI::HiDpi::{
        DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        SetThreadDpiAwarenessContext,
    },
};
use windows_core::Owned;

pub(super) struct DpiContext(DPI_AWARENESS_CONTEXT);
impl DpiContext {
    pub(super) fn enter() -> windows_result::Result<Self> {
        // SAFETY: changes only this UI thread and retains its prior context for restoration.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows_result::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: restores the same UI thread's context captured by enter.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
#[cfg(test)]
thread_local! { static FAIL_THEME_BRUSH: Cell<bool> = const { Cell::new(false) }; }
/// Private native fixture seam: fail only this view's new theme-brush allocations.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "only the focused theme-failure native fixture uses this seam"
)]
pub fn with_theme_brush_failure_for_test<T>(operation: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            FAIL_THEME_BRUSH.set(self.0);
        }
    }
    let _reset = Reset(FAIL_THEME_BRUSH.replace(true));
    operation()
}
pub(super) struct ThemeBrush(pub(super) Owned<HBRUSH>);
impl ThemeBrush {
    fn new(color: u32) -> windows_result::Result<Self> {
        #[cfg(test)]
        if FAIL_THEME_BRUSH.get() {
            return Err(windows_result::Error::new(
                windows::Win32::Foundation::E_OUTOFMEMORY,
                "private theme brush allocation failure",
            ));
        }
        // SAFETY: the returned brush is uniquely owned and retained until HWND destruction.
        let brush = unsafe { CreateSolidBrush(COLORREF(color)) };
        if brush.is_invalid() {
            Err(windows_result::Error::from_thread())
        } else {
            // SAFETY: successful creation returned a unique brush, never a shared system brush.
            Ok(Self(unsafe { Owned::new(brush) }))
        }
    }
}

pub(super) struct ThemeResources {
    // State is released after child destruction; retain the original font-before-brush drop order.
    pub font: RefCell<Owned<HFONT>>,
    pub color_mode: Cell<RankingColorMode>,
    pub dark: Cell<bool>,
    pub brushes: Option<[ThemeBrush; 2]>,
    pub error: RefCell<Option<String>>,
}
impl ThemeResources {
    pub fn new(color_mode: RankingColorMode) -> Self {
        let brushes = ThemeBrush::new(0x00f9_f9f9)
            .and_then(|light| Ok([light, ThemeBrush::new(0x0020_2020)?]));
        let error = brushes.as_ref().err().map(ToString::to_string);
        Self {
            color_mode: Cell::new(color_mode),
            dark: Cell::new(color_mode.is_dark()),
            brushes: brushes.ok(),
            error: RefCell::new(error),
            font: RefCell::new(Owned::default()),
        }
    }
    pub fn colors(&self) -> (u32, u32) {
        if self.brushes.is_none() {
            // SAFETY: reads borrowed Windows system colors; no resource is allocated.
            unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
        } else if self.dark.get() {
            (0x0020_2020, 0x00f0_f0f0)
        } else {
            (0x00f9_f9f9, 0x001e_1e1e)
        }
    }
    pub fn brush(&self) -> HBRUSH {
        self.brushes.as_ref().map_or_else(
            // SAFETY: borrowed system brush is never owned or deleted by this window.
            || unsafe { GetSysColorBrush(COLOR_WINDOW) },
            |brushes| *brushes[usize::from(self.dark.get())].0,
        )
    }
}
