#![allow(
    unsafe_code,
    reason = "UI-thread Win32 floating view owns its HWND and GDI resources"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::skin::NativeSkin;
use super::{FLOATING_CHANGED, FloatingSettings, SHOW_FLOATING, fit_position};
use crate::skins::{LegacySkin, SkinSettings};
use crate::{
    display_settings::DisplayContent, host_shortcuts::FLOATING_SHORTCUT_MESSAGE,
    taskbar::TASKBAR_MENU_MESSAGE,
};
use std::cell::{Cell, RefCell};
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
            DEFAULT_QUALITY, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
            FF_SWISS, FillRect, GetDC, GetMonitorInfoW, GetStockObject, GetTextExtentPoint32W,
            HBRUSH, HDC, HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromRect, MonitorFromWindow, OUT_DEFAULT_PRECIS, ReleaseDC, SelectObject,
            SetBkMode, SetTextColor, TRANSPARENT, UpdateWindow, WHITE_BRUSH,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                BPBF_COMPATIBLEBITMAP, BeginBufferedPaint, BufferedPaintInit, BufferedPaintUnInit,
                EndBufferedPaint,
            },
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow,
                GWL_EXSTYLE, GWLP_USERDATA, GetClassNameW, GetClientRect, GetForegroundWindow,
                GetWindowLongPtrW, GetWindowRect, HTCAPTION, HTCLIENT, HWND_NOTOPMOST,
                HWND_TOPMOST, IDC_ARROW, IsWindow, IsWindowVisible, LWA_ALPHA, LoadCursorW,
                PostMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetLayeredWindowAttributes,
                SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE,
                WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DPICHANGED, WM_EXITSIZEMOVE,
                WM_LBUTTONDBLCLK, WM_MOVING, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST,
                WM_NCLBUTTONDBLCLK, WM_NCRBUTTONUP, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

const CLASS: PCWSTR = w!("TrafficMonitorRs.Floating.v1");
/// A floating view keeps physical geometry even when its settings controller is DPI-unaware.
struct DpiContext(DPI_AWARENESS_CONTEXT);
impl DpiContext {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: changes only the current UI thread and saves its previous context for Drop.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: restores the same UI thread's saved context.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
struct State {
    controller: HWND,
    settings: RefCell<FloatingSettings>,
    content: RefCell<DisplayContent>,
    font: Cell<HFONT>,
    columns: RefCell<Vec<i32>>,
    fullscreen: Cell<bool>,
    skin: RefCell<Option<NativeSkin>>,
    per_pixel: Cell<bool>,
    presentation_enabled: Cell<bool>,
}
/// A native floating view, exclusively used and destroyed on its creating UI thread.
pub struct FloatingWindow {
    hwnd: HWND,
    state: Box<State>,
}

impl FloatingWindow {
    /// # Errors
    /// Returns native allocation/layout errors to desktop startup. This view never owns the collector.
    pub fn create(
        controller: HWND,
        settings: FloatingSettings,
        content: DisplayContent,
    ) -> windows::core::Result<Self> {
        let view = Self::create_deferred(controller, settings, content)?;
        view.present()?;
        Ok(view)
    }
    /// Prepares a hidden view so startup can restore its skin before the first visible frame.
    /// The requested visibility is retained; call `present` after restoring initial resources.
    /// # Errors
    /// Returns native allocation, style or layout failures.
    pub fn create_deferred(
        controller: HWND,
        settings: FloatingSettings,
        content: DisplayContent,
    ) -> windows::core::Result<Self> {
        let _dpi = DpiContext::enter()?;
        // SAFETY: shared system resources and class identifiers live for the process lifetime.
        let instance = unsafe { HINSTANCE(GetModuleHandleW(None)?.0) };
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            style: CS_DBLCLKS,
            ..Default::default()
        };
        // SAFETY: registration is idempotent on this UI thread; CreateWindowEx reports actual failure.
        unsafe {
            RegisterClassW(&raw const class);
        }
        let state = Box::new(State {
            controller,
            settings: RefCell::new(settings),
            content: RefCell::new(content),
            font: Cell::new(HFONT::default()),
            columns: RefCell::new(vec![180, 180]),
            fullscreen: Cell::new(false),
            skin: RefCell::new(None),
            per_pixel: Cell::new(false),
            presentation_enabled: Cell::new(false),
        });
        // SAFETY: Box supplies a stable pointer until the window is destroyed before State is dropped.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                CLASS,
                w!("TrafficMonitor"),
                WS_POPUP,
                0,
                0,
                360,
                64,
                Some(controller),
                None,
                Some(instance),
                Some((&raw const *state).cast()),
            )?
        };
        let view = Self { hwnd, state };
        let mut settings = view.settings();
        // SAFETY: the HWND is live and belongs to this UI thread.
        settings.dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        view.apply(settings)?;
        Ok(view)
    }
    /// Shows the prepared view according to the user's visibility and fullscreen settings.
    /// # Errors
    /// Returns a failed thread DPI context change.
    pub fn present(&self) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        self.state.presentation_enabled.set(true);
        self.state.visibility(self.hwnd);
        Ok(())
    }
    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }
    /// Returns this owned view's physical screen bounds, independent of caller DPI awareness.
    /// # Errors
    /// Reports an invalid native HWND or failed thread DPI context change.
    pub fn bounds(&self) -> windows::core::Result<RECT> {
        let _dpi = DpiContext::enter()?;
        let mut bounds = RECT::default();
        // SAFETY: the owned live HWND is queried synchronously into a writable RECT.
        unsafe {
            GetWindowRect(self.hwnd, &raw mut bounds)?;
        }
        Ok(bounds)
    }
    #[must_use]
    pub fn has_skin(&self) -> bool {
        self.state.skin.borrow().is_some()
    }
    #[must_use]
    pub fn skin_items(&self) -> Option<Vec<crate::display_settings::MonitorItem>> {
        self.state
            .skin
            .borrow()
            .as_ref()
            .map(|s| s.model.monitor_items())
    }
    /// Replaces only view resources. Collection and history remain owned by the controller.
    /// # Errors
    /// Returns unreadable bitmap/native layout failures; load failure keeps the previous skin.
    pub fn set_skin(
        &self,
        model: Option<LegacySkin>,
        settings: SkinSettings,
    ) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        let skin = model
            .map(|model| NativeSkin::load(model, settings))
            .transpose()?;
        let previous_settings = self.state.settings.borrow().clone();
        let previous = self.state.skin.replace(skin);
        let result = self
            .state
            .styles(self.hwnd)
            .and_then(|()| self.state.layout(self.hwnd));
        if result.is_err() {
            self.state.skin.replace(previous);
            self.state.settings.replace(previous_settings);
            // Restore the last usable resources and geometry after a native rendering failure.
            let _ = self
                .state
                .styles(self.hwnd)
                .and_then(|()| self.state.layout(self.hwnd));
        }
        result
    }
    #[must_use]
    pub fn settings(&self) -> FloatingSettings {
        self.state.settings.borrow().clone()
    }
    /// # Errors
    /// Returns native style or layout failures.
    pub fn apply(&self, mut settings: FloatingSettings) -> windows::core::Result<()> {
        settings.validate().map_err(|e| {
            windows::core::Error::new(windows::Win32::Foundation::E_INVALIDARG, e.to_string())
        })?;
        let _dpi = DpiContext::enter()?;
        // SAFETY: the live floating HWND captures its own PMv2 context; persisted DPI is metadata.
        settings.dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let previous = self.state.settings.replace(settings);
        if let Err(error) = self
            .state
            .styles(self.hwnd)
            .and_then(|()| self.state.layout(self.hwnd))
        {
            self.state.settings.replace(previous);
            let _ = self
                .state
                .styles(self.hwnd)
                .and_then(|()| self.state.layout(self.hwnd));
            return Err(error);
        }
        self.state.visibility(self.hwnd);
        Ok(())
    }
    /// Restores an accessible window from the tray even after hiding, locking or mouse-through.
    /// # Errors
    /// Returns a native layout/style failure.
    pub fn recover(&self) -> windows::core::Result<()> {
        let mut settings = self.settings();
        settings.visible = true;
        settings.click_through = false;
        settings.locked = false;
        settings.position = None;
        self.state.fullscreen.set(false);
        self.apply(settings)
    }
    /// Accepts the shared display model; no sampling or history work occurs in this view.
    /// # Errors
    /// Returns native text/layout failures.
    pub fn update(&self, content: DisplayContent) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        if *self.state.content.borrow() == content {
            return Ok(());
        }
        let resize = self.state.content.borrow().width_hints() != content.width_hints();
        self.state.content.replace(content);
        if resize {
            self.state.layout(self.hwnd)
        } else {
            self.state.text(self.hwnd)
        }
    }
    /// Applies the controller's fullscreen observation without changing the user's visibility choice.
    pub fn observe_fullscreen(&self, fullscreen: bool) {
        self.state.fullscreen.set(fullscreen);
        self.state.visibility(self.hwnd);
    }
    /// Reconciles current monitor/work area and the foreground fullscreen state.
    /// # Errors
    /// Returns native geometry failures.
    pub fn reconcile(&self) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        // SAFETY: only window metadata from the current desktop is read.
        let full = unsafe {
            let foreground = GetForegroundWindow();
            if foreground == self.hwnd
                || foreground == self.state.controller
                || foreground.0.is_null()
            {
                false
            } else {
                let mut rect = RECT::default();
                let mut monitor = MONITORINFO {
                    cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
                    ..Default::default()
                };
                GetWindowRect(foreground, &raw mut rect).is_ok()
                    && GetMonitorInfoW(
                        MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST),
                        &raw mut monitor,
                    )
                    .as_bool()
                    && foreground_covers_monitor(rect, monitor.rcMonitor)
                    && !is_shell(foreground)
            }
        };
        self.observe_fullscreen(full);
        Ok(())
    }
    /// Refits the window after monitor topology, work area, or DPI changes.
    /// # Errors
    /// Returns a native geometry failure.
    pub fn environment_changed(&self) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        self.state.layout(self.hwnd)
    }
}
impl Drop for FloatingWindow {
    fn drop(&mut self) {
        // SAFETY: destroys this UI thread's HWND before releasing its callback state.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        // SAFETY: window destruction completed; this font is not selected into any live DC.
        unsafe {
            if !self.font.get().is_invalid() {
                let _ = DeleteObject(self.font.get().into());
            }
        }
    }
}
impl State {
    fn visibility(&self, hwnd: HWND) {
        let visible = {
            let s = self.settings.borrow();
            self.presentation_enabled.get()
                && s.visible
                && !(s.always_on_top && s.hide_fullscreen && self.fullscreen.get())
        };
        // SAFETY: showing/hiding only this view never activates it or changes the collector.
        unsafe {
            let was_visible = IsWindowVisible(hwnd).as_bool();
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if visible && !was_visible {
                // Startup may still be busy before GetMessage; submit the first complete GDI frame now.
                let _ = UpdateWindow(hwnd);
            }
        }
    }
    fn styles(&self, hwnd: HWND) -> windows::core::Result<()> {
        let s = self.settings.borrow();
        let png = self.skin.borrow().as_ref().is_some_and(|s| s.model.png);
        // SAFETY: this view owns its styles and is always layered, allowing real mouse-through.
        unsafe {
            if self.per_pixel.replace(png) != png {
                let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(
                    hwnd,
                    GWL_EXSTYLE,
                    old & !isize::try_from(WS_EX_LAYERED.0).expect("style fits"),
                );
            }
            let style = WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_LAYERED
                | if s.click_through {
                    WS_EX_TRANSPARENT
                } else {
                    WINDOW_EX_STYLE(0)
                };
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                isize::try_from(style.0).expect("styles fit x64 LONG_PTR"),
            );
            if !png {
                SetLayeredWindowAttributes(hwnd, COLORREF(0), s.alpha(), LWA_ALPHA)?;
            }
            SetWindowPos(
                hwnd,
                Some(if s.always_on_top {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )?;
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_lines,
        reason = "GDI font selection, measurement and native placement share one synchronous lifetime"
    )]
    fn layout(&self, hwnd: HWND) -> windows::core::Result<()> {
        let settings = self.settings.borrow().clone();
        let dpi = settings.dpi;
        let scaled = |n: i32| n * i32::try_from(dpi).unwrap_or(96) / 96;
        // SAFETY: all GDI objects/DCs are owned or borrowed synchronously on this thread.
        unsafe {
            let skin = self.skin.borrow();
            let skin_font = skin
                .as_ref()
                .map(|s| s.settings.font.as_ref().unwrap_or(&s.model.font));
            let face: Vec<u16> = skin_font
                .map_or("Segoe UI", |f| f.name.as_str())
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let style = skin_font.map_or(0, |f| f.style);
            let font = CreateFontW(
                -skin_font.map_or_else(
                    || scaled(16),
                    |f| (f.points * i32::try_from(dpi).unwrap_or(96) + 36) / 72,
                ),
                0,
                0,
                0,
                if style & 1 != 0 { 700 } else { 400 },
                u32::from(style & 2 != 0),
                u32::from(style & 4 != 0),
                u32::from(style & 8 != 0),
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                if skin_font.is_some() {
                    DEFAULT_QUALITY
                } else {
                    CLEARTYPE_QUALITY
                },
                if skin_font.is_some() {
                    u32::from(FF_SWISS.0)
                } else {
                    0
                },
                PCWSTR(face.as_ptr()),
            );
            if font.is_invalid() {
                return Err(windows::core::Error::from_thread());
            }
            let dc = GetDC(Some(hwnd));
            if dc.is_invalid() {
                let _ = DeleteObject(font.into());
                return Err(windows::core::Error::from_thread());
            }
            let previous = SelectObject(dc, font.into());
            let mut columns =
                vec![scaled(80); self.content.borrow().lines().len().div_ceil(2).max(1)];
            for (i, text) in self.content.borrow().width_hints().iter().enumerate() {
                let mut size = SIZE::default();
                let text: Vec<_> = text.encode_utf16().collect();
                let _ = GetTextExtentPoint32W(dc, &text, &raw mut size);
                columns[i / 2] = columns[i / 2].max(size.cx + scaled(20));
            }
            SelectObject(dc, previous);
            ReleaseDC(Some(hwnd), dc);
            let old = self.font.replace(font);
            if !old.is_invalid() {
                let _ = DeleteObject(old.into());
            }
            let count = self.content.borrow().lines().len();
            let rows = i32::try_from(count.clamp(1, 2)).expect("one or two rows");
            let size = skin.as_ref().map_or_else(
                || (columns.iter().sum(), scaled(24) * rows + scaled(12)),
                |s| {
                    let l = s.model.layout(s.settings.large);
                    (scaled(l.width), scaled(l.height))
                },
            );
            self.columns.replace(columns);
            let p = settings.position.unwrap_or((20, 20));
            let candidate = RECT {
                left: p.0,
                top: p.1,
                right: p.0.saturating_add(size.0),
                bottom: p.1.saturating_add(size.1),
            };
            let mut monitor = MONITORINFO {
                cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>())
                    .expect("MONITORINFO fits DWORD"),
                ..Default::default()
            };
            if !GetMonitorInfoW(
                MonitorFromRect(&raw const candidate, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .as_bool()
            {
                return Err(windows::core::Error::from_thread());
            }
            let work = monitor.rcWork;
            let p = if settings.allow_outside == Some(true) {
                p
            } else {
                fit_position(p, size, (work.left, work.top, work.right, work.bottom))
            };
            SetWindowPos(
                hwnd,
                None,
                p.0,
                p.1,
                size.0,
                size.1,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
            self.settings.borrow_mut().position = Some(p);
            if let Some(skin) = skin.as_ref() {
                skin.region(hwnd, dpi)?;
            } else {
                let _ = windows::Win32::Graphics::Gdi::SetWindowRgn(hwnd, None, true);
            }
        }
        self.text(hwnd)
    }
    fn text(&self, hwnd: HWND) -> windows::core::Result<()> {
        if let Some(skin) = self.skin.borrow().as_ref() {
            let settings = self.settings.borrow();
            skin.update_layer(hwnd, &self.content.borrow(), settings.dpi, settings.alpha())?;
        }
        let text: Vec<_> = self
            .content
            .borrow()
            .text()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: synchronous text copying and invalidation on this view's live UI-thread HWND.
        unsafe {
            SetWindowTextW(hwnd, PCWSTR(text.as_ptr()))?;
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        Ok(())
    }
}
/// True only when the foreground covers this view's whole physical monitor.
#[must_use]
pub fn foreground_covers_monitor(foreground: RECT, monitor: RECT) -> bool {
    foreground.left <= monitor.left
        && foreground.top <= monitor.top
        && foreground.right >= monitor.right
        && foreground.bottom >= monitor.bottom
}
unsafe fn is_shell(hwnd: HWND) -> bool {
    let mut class = [0u16; 256];
    // SAFETY: the local class buffer is writable and the HWND is used only for metadata.
    let n = unsafe { GetClassNameW(hwnd, &mut class) };
    matches!(
        String::from_utf16_lossy(&class[..usize::try_from(n).unwrap_or(0)]).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd"
    )
}
#[allow(
    clippy::too_many_lines,
    reason = "one native message dispatch keeps state lifetime visible"
)]
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: WM_NCCREATE carries our stable State pointer from CreateWindowExW.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
    }
    // SAFETY: the owner keeps State live until DestroyWindow returns; NCDESTROY clears it.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        let s = unsafe { &*pointer };
        match message {
            WM_NCHITTEST => {
                return LRESULT(
                    if s.settings.borrow().locked {
                        HTCLIENT
                    } else {
                        HTCAPTION
                    }
                    .try_into()
                    .expect("hit test constants fit LONG_PTR"),
                );
            }
            WM_LBUTTONDBLCLK | WM_NCLBUTTONDBLCLK => {
                // SAFETY: posts a value-only command to the controller; no borrowed pointers escape.
                unsafe {
                    let _ = PostMessageW(
                        Some(s.controller),
                        FLOATING_SHORTCUT_MESSAGE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                return LRESULT(0);
            }
            WM_CONTEXTMENU | WM_NCRBUTTONUP => {
                unsafe {
                    let _ = PostMessageW(Some(s.controller), TASKBAR_MENU_MESSAGE, wp, lp);
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                unsafe {
                    let _ = PostMessageW(
                        Some(s.controller),
                        WM_COMMAND,
                        WPARAM(usize::from(SHOW_FLOATING)),
                        LPARAM(0),
                    );
                }
                return LRESULT(0);
            }
            WM_EXITSIZEMOVE => {
                let mut rect = RECT::default();
                unsafe {
                    if GetWindowRect(hwnd, &raw mut rect).is_ok() {
                        s.settings.borrow_mut().position = Some((rect.left, rect.top));
                    }
                }
                let _ = s.layout(hwnd);
                unsafe {
                    let _ =
                        PostMessageW(Some(s.controller), FLOATING_CHANGED, WPARAM(1), LPARAM(0));
                }
            }
            WM_MOVING if s.settings.borrow().allow_outside != Some(true) => {
                // SAFETY: WM_MOVING supplies a writable RECT for this synchronous move operation.
                let rect = unsafe { &mut *(lp.0 as *mut RECT) };
                let mut monitor = MONITORINFO {
                    cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>())
                        .expect("MONITORINFO fits"),
                    ..Default::default()
                };
                // SAFETY: both RECT and MONITORINFO live for the complete metadata query.
                if unsafe {
                    GetMonitorInfoW(
                        MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST),
                        &raw mut monitor,
                    )
                }
                .as_bool()
                {
                    let size = (
                        rect.right.saturating_sub(rect.left),
                        rect.bottom.saturating_sub(rect.top),
                    );
                    let work = monitor.rcWork;
                    let p = fit_position(
                        (rect.left, rect.top),
                        size,
                        (work.left, work.top, work.right, work.bottom),
                    );
                    *rect = RECT {
                        left: p.0,
                        top: p.1,
                        right: p.0.saturating_add(size.0),
                        bottom: p.1.saturating_add(size.1),
                    };
                }
                return LRESULT(1);
            }
            WM_DPICHANGED => {
                // SAFETY: Windows supplies a valid suggested RECT for this synchronous message.
                let rect = unsafe { &*(lp.0 as *const RECT) };
                {
                    let mut settings = s.settings.borrow_mut();
                    settings.position = Some((rect.left, rect.top));
                    settings.dpi = u32::try_from(wp.0 & 0xffff)
                        .expect("DPI masked to WORD")
                        .clamp(48, 960);
                }
                let _ = s.layout(hwnd);
                unsafe {
                    let _ =
                        PostMessageW(Some(s.controller), FLOATING_CHANGED, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: Begin/EndPaint are paired, and the owned font is restored before return.
                unsafe {
                    let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &raw mut paint);
                    let mut client = RECT::default();
                    let _ = GetClientRect(hwnd, &raw mut client);
                    // Compose the complete background and text before exposing the next frame.
                    // Native allocation failure falls back to the current complete frame.
                    let initialized = BufferedPaintInit().is_ok();
                    let mut buffered_dc = HDC::default();
                    let buffer = if initialized {
                        BeginBufferedPaint(
                            dc,
                            &raw const client,
                            BPBF_COMPATIBLEBITMAP,
                            None,
                            &raw mut buffered_dc,
                        )
                    } else {
                        0
                    };
                    let dc = if buffer != 0 { buffered_dc } else { dc };
                    let _ = FillRect(dc, &raw const client, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                    let previous = SelectObject(dc, s.font.get().into());
                    SetTextColor(dc, COLORREF(0x0020_2020));
                    SetBkMode(dc, TRANSPARENT);
                    let dpi = i32::try_from(s.settings.borrow().dpi).unwrap_or(96);
                    if let Some(skin) = s.skin.borrow().as_ref() {
                        skin.paint(dc, &s.content.borrow(), s.settings.borrow().dpi);
                    } else {
                        for (i, text) in s.content.borrow().lines().iter().enumerate() {
                            let col = i / 2;
                            let row = i32::try_from(i % 2).expect("one or two rows");
                            let columns = s.columns.borrow();
                            let x: i32 = columns[..col].iter().sum();
                            let mut bounds = RECT {
                                left: x + 10 * dpi / 96,
                                top: (6 + 24 * row) * dpi / 96,
                                right: x + columns[col],
                                bottom: (30 + 24 * row) * dpi / 96,
                            };
                            DrawTextW(
                                dc,
                                &mut text.encode_utf16().collect::<Vec<_>>(),
                                &raw mut bounds,
                                DT_SINGLELINE | DT_VCENTER,
                            );
                        }
                    }
                    SelectObject(dc, previous);
                    if buffer != 0 {
                        let _ = EndBufferedPaint(buffer, true);
                    }
                    if initialized {
                        let _ = BufferedPaintUnInit();
                    }
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            },
            _ => {}
        }
    }
    // SAFETY: unhandled OS arguments are forwarded unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
