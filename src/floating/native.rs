#![allow(
    unsafe_code,
    reason = "UI-thread Win32 floating view owns its HWND and presentation resources"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::skin::NativeSkin;
use super::{FLOATING_CHANGED, FloatingSettings, SHOW_FLOATING, fit_position};
use crate::graphics::{self, CompositionRenderer, Font, Frame, Rect, TextAlign};
use crate::skins::Surface;
use crate::skins::{LegacySkin, SkinSettings};
use crate::{
    display_settings::DisplayContent, host_shortcuts::FLOATING_SHORTCUT_MESSAGE,
    taskbar::TASKBAR_MENU_MESSAGE,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{
            ERROR_SUCCESS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SetLastError,
            WPARAM,
        },
        Graphics::Gdi::{
            BeginPaint, EndPaint, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromRect, MonitorFromWindow, UpdateWindow,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow,
                GWL_EXSTYLE, GWLP_USERDATA, GetClassNameW, GetClientRect, GetForegroundWindow,
                GetWindowLongPtrW, GetWindowRect, HTCAPTION, HTCLIENT, HWND_NOTOPMOST,
                HWND_TOPMOST, IDC_ARROW, IsWindow, IsWindowVisible, LoadCursorW, PostMessageW,
                RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
                SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_COMMAND,
                WM_CONTEXTMENU, WM_DPICHANGED, WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK, WM_MOVING,
                WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCRBUTTONUP,
                WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
                WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

const CLASS: PCWSTR = w!("TrafficMonitorRs.Floating.v1");
const RENDER_MESSAGE: u32 = WM_APP + 0x3c8;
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
    font: RefCell<Option<Font>>,
    columns: RefCell<Vec<f32>>,
    renderer: RefCell<Option<CompositionRenderer>>,
    layered_surface: RefCell<Option<Surface>>,
    dirty: Cell<bool>,
    render_queued: Cell<bool>,
    rendering: Cell<bool>,
    layout_active: Cell<bool>,
    layout_pending: Cell<bool>,
    submitted_revision: Cell<u64>,
    submitted_alpha: Cell<u8>,
    fullscreen: Cell<bool>,
    skin: RefCell<Option<Rc<NativeSkin>>>,
    layered: Cell<bool>,
    presentation_enabled: Cell<bool>,
    _graphics: graphics::Runtime,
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
            font: RefCell::new(None),
            columns: RefCell::new(vec![180.0, 180.0]),
            renderer: RefCell::new(None),
            layered_surface: RefCell::new(None),
            dirty: Cell::new(true),
            render_queued: Cell::new(false),
            rendering: Cell::new(false),
            layout_active: Cell::new(false),
            layout_pending: Cell::new(false),
            submitted_revision: Cell::new(0),
            submitted_alpha: Cell::new(255),
            fullscreen: Cell::new(false),
            skin: RefCell::new(None),
            layered: Cell::new(false),
            presentation_enabled: Cell::new(false),
            _graphics: graphics::Runtime::new().map_err(crate::skins::native_error)?,
        });
        // SAFETY: Box supplies a stable pointer until the window is destroyed before State is dropped.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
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
        self.state.render_pending(self.hwnd)?;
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
        graphics::invalidate_bitmap_cache();
        let skin = model
            .map(|model| NativeSkin::load(model, settings).map(Rc::new))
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
    /// Submits a dirty frame on the owning UI thread.
    /// # Errors
    /// Returns Direct2D, composition or layered presentation failures.
    pub fn render_pending(&self) -> windows::core::Result<()> {
        let _dpi = DpiContext::enter()?;
        self.state.render_pending(self.hwnd)
    }

    /// Number of complete frames successfully submitted by this view.
    #[must_use]
    pub fn submitted_revision(&self) -> u64 {
        self.state.submitted_revision.get()
    }

    /// Effective whole-view alpha submitted to the selected presenter.
    #[must_use]
    pub fn presentation_alpha(&self) -> u8 {
        self.state.submitted_alpha.get()
    }

    /// Whether this view uses the pixel-alpha/cross-process-input compatibility presenter.
    #[must_use]
    pub fn uses_layered_presentation(&self) -> bool {
        self.state.layered.get()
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
        self.state.release_presenter();
        // SAFETY: releases the composition target before its UI-thread HWND and callback state.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
struct Busy<'a>(&'a Cell<bool>);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl State {
    // Temporary CI diagnostics for the click-through transition; remove once the style loss is located.
    fn trace_styles(&self, hwnd: HWND, stage: &str) {
        if std::env::var_os("TM_FLOATING_STYLE_TRACE").is_none() {
            return;
        }
        let settings = self.settings.borrow().clone();
        // SAFETY: diagnostics read only this owned HWND's style; no pointers or borrows escape.
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        eprintln!(
            "floating-style {stage}: exstyle={style:#010x}, layered={}, settings={settings:?}",
            self.layered.get()
        );
    }

    fn release_presenter(&self) {
        let renderer = self.renderer.borrow_mut().take();
        let surface = self.layered_surface.borrow_mut().take();
        // COM release can dispatch native callbacks; release every RefCell borrow first.
        drop(renderer);
        drop(surface);
    }

    fn visibility(&self, hwnd: HWND) {
        let visible = {
            let settings = self.settings.borrow();
            self.presentation_enabled.get()
                && settings.visible
                && !(settings.always_on_top && settings.hide_fullscreen && self.fullscreen.get())
        };
        // SAFETY: showing this owned view never activates it; first-frame drawing precedes this call.
        unsafe {
            let was_visible = IsWindowVisible(hwnd).as_bool();
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if visible && !was_visible {
                let _ = UpdateWindow(hwnd);
            }
        }
        self.trace_styles(hwnd, "after_visibility");
    }

    fn request_render(&self, hwnd: HWND) {
        self.dirty.set(true);
        if !self.render_queued.replace(true) {
            // SAFETY: value-only wakeup to this owned HWND; destruction discards queued messages.
            unsafe {
                if PostMessageW(Some(hwnd), RENDER_MESSAGE, WPARAM(0), LPARAM(0)).is_err() {
                    self.render_queued.set(false);
                }
            }
        }
    }

    fn styles(&self, hwnd: HWND) -> windows::core::Result<()> {
        let settings = self.settings.borrow().clone();
        // PNG holes and whole-window click-through retain Windows' documented layered hit testing.
        // Both presenters consume Direct2D/DirectWrite content.
        let layered = settings.click_through
            || self
                .skin
                .borrow()
                .as_ref()
                .is_some_and(|skin| skin.model.png);
        if self.layered.replace(layered) != layered {
            self.release_presenter();
        }
        let presenter_style = if layered {
            WS_EX_LAYERED
        } else {
            WS_EX_NOREDIRECTIONBITMAP
        };
        let input_style = if settings.click_through {
            WS_EX_TRANSPARENT
        } else {
            WINDOW_EX_STYLE(0)
        };
        let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | presenter_style | input_style;
        // SAFETY: all Rust borrows are released before style/position messages can reenter this HWND.
        unsafe {
            SetLastError(ERROR_SUCCESS);
            let previous = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style.0 as isize);
            let last_error = GetLastError();
            let result = if previous == 0 && last_error != ERROR_SUCCESS {
                Err(windows::core::Error::from_thread())
            } else {
                Ok(())
            };
            if std::env::var_os("TM_FLOATING_STYLE_TRACE").is_some() {
                eprintln!(
                    "floating-style write: requested={:#010x}, previous={previous:#010x}, last_error={}",
                    style.0, last_error.0
                );
            }
            self.trace_styles(hwnd, "after_style_write");
            result?;
            SetWindowPos(
                hwnd,
                Some(if settings.always_on_top {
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
        self.trace_styles(hwnd, "after_style_SetWindowPos");
        self.request_render(hwnd);
        Ok(())
    }

    fn layout(&self, hwnd: HWND) -> windows::core::Result<()> {
        self.layout_pending.set(true);
        if self.layout_active.replace(true) {
            return Ok(());
        }
        {
            let _busy = Busy(&self.layout_active);
            while self.layout_pending.replace(false) {
                self.layout_once(hwnd)?;
            }
        }
        self.text(hwnd)
    }

    fn layout_once(&self, hwnd: HWND) -> windows::core::Result<()> {
        let settings = self.settings.borrow().clone();
        let content = self.content.borrow().clone();
        let skin = self.skin.borrow().clone();
        let scale = settings.dpi as f32 / 96.0;
        let spec = skin
            .as_ref()
            .map(|skin| skin.settings.font.as_ref().unwrap_or(&skin.model.font));
        let font = Font::new(
            spec.map_or("Segoe UI", |font| font.name.as_str()),
            spec.map_or(16.0, |font| font.points as f32 * 96.0 / 72.0),
            spec.map_or(0, |font| font.style),
        )
        .map_err(crate::skins::native_error)?;
        let mut columns = vec![80.0_f32; content.lines().len().div_ceil(2).max(1)];
        for (index, text) in content.width_hints().iter().enumerate() {
            columns[index / 2] = columns[index / 2]
                .max(font.measure(text).map_err(crate::skins::native_error)?.0 + 20.0);
        }
        let rows = content.lines().len().clamp(1, 2);
        let size = skin.as_ref().map_or_else(
            || {
                (
                    (columns.iter().sum::<f32>() * scale).ceil() as i32,
                    ((24 * rows + 12) as f32 * scale).ceil() as i32,
                )
            },
            |skin| {
                let layout = skin.model.layout(skin.settings.large);
                (
                    layout.width * settings.dpi as i32 / 96,
                    layout.height * settings.dpi as i32 / 96,
                )
            },
        );
        if size.0 <= 0 || size.1 <= 0 {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_INVALIDARG,
                "浮窗图片尺寸必须为正数",
            ));
        }
        self.font.replace(Some(font));
        self.columns.replace(columns);
        let position = settings.position.unwrap_or((20, 20));
        let candidate = RECT {
            left: position.0,
            top: position.1,
            right: position.0.saturating_add(size.0),
            bottom: position.1.saturating_add(size.1),
        };
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: only local value snapshots are held while querying and applying native geometry.
        unsafe {
            if !GetMonitorInfoW(
                MonitorFromRect(&raw const candidate, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .as_bool()
            {
                return Err(windows::core::Error::from_thread());
            }
            let work = monitor.rcWork;
            let position = if settings.allow_outside == Some(true) {
                position
            } else {
                fit_position(
                    position,
                    size,
                    (work.left, work.top, work.right, work.bottom),
                )
            };
            SetWindowPos(
                hwnd,
                None,
                position.0,
                position.1,
                size.0,
                size.1,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
            self.trace_styles(hwnd, "after_layout_SetWindowPos");
            self.settings.borrow_mut().position = Some(position);
            if let Some(skin) = skin.as_ref() {
                skin.region(hwnd, settings.dpi)?;
            } else {
                let _ = windows::Win32::Graphics::Gdi::SetWindowRgn(hwnd, None, true);
            }
        }
        self.trace_styles(hwnd, "after_region");
        self.request_render(hwnd);
        Ok(())
    }

    fn text(&self, hwnd: HWND) -> windows::core::Result<()> {
        let text: Vec<_> = self
            .content
            .borrow()
            .text()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: SetWindowText copies the local string synchronously and no RefCell borrow escapes.
        unsafe {
            SetWindowTextW(hwnd, PCWSTR(text.as_ptr()))?;
        }
        self.request_render(hwnd);
        self.render_pending(hwnd)
    }

    fn render_pending(&self, hwnd: HWND) -> windows::core::Result<()> {
        if !self.dirty.get() || self.rendering.replace(true) {
            return Ok(());
        }
        let _busy = Busy(&self.rendering);
        self.render_queued.set(false);
        self.dirty.set(false);
        let result = self.render_frame(hwnd);
        match result {
            Ok(true) => {
                self.submitted_revision
                    .set(self.submitted_revision.get().wrapping_add(1));
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(error) => {
                self.dirty.set(true);
                Err(error)
            }
        }
    }

    fn render_frame(&self, hwnd: HWND) -> windows::core::Result<bool> {
        let settings = self.settings.borrow().clone();
        let content = self.content.borrow().clone();
        let skin = self.skin.borrow().clone();
        let columns = self.columns.borrow().clone();
        let font = self
            .font
            .borrow()
            .clone()
            .ok_or_else(|| crate::skins::native_error("浮窗文字布局尚未准备完成".into()))?;
        let mut client = RECT::default();
        // SAFETY: the owned HWND remains live and the output RECT is writable.
        unsafe {
            GetClientRect(hwnd, &raw mut client)?;
        }
        let (width, height) = (client.right - client.left, client.bottom - client.top);
        if width <= 0 || height <= 0 {
            self.dirty.set(true);
            return Ok(false);
        }
        let draw = |frame: &mut Frame<'_, '_>| -> Result<(), String> {
            if let Some(skin) = skin.as_ref() {
                return skin.draw(frame, &content, settings.dpi);
            }
            frame.clear(0x00ff_ffff, 1.0);
            for (index, text) in content.lines().iter().enumerate() {
                let column = index / 2;
                let row = index % 2;
                let x: f32 = columns[..column].iter().sum();
                frame.text(
                    &font,
                    text,
                    Rect {
                        x: x + 10.0,
                        y: 6.0 + 24.0 * row as f32,
                        width: columns[column] - 10.0,
                        height: 24.0,
                    },
                    TextAlign::Left,
                    false,
                    0x0020_2020,
                )?;
            }
            Ok(())
        };
        if self.layered.get() {
            let pixels = graphics::render_offscreen(width, height, settings.dpi, draw)
                .map_err(crate::skins::native_error)?;
            let mut surface = self.layered_surface.borrow_mut().take();
            if surface
                .as_ref()
                .is_none_or(|surface| surface.width != width || surface.height != height)
            {
                surface = Some(Surface::new(width, height)?);
            }
            let mut surface = surface.expect("positive-size layered surface was allocated");
            surface.copy(&pixels);
            let result = present_layered(hwnd, &surface, settings.alpha());
            self.trace_styles(hwnd, "after_UpdateLayeredWindow");
            self.layered_surface.replace(Some(surface));
            if result.is_ok() {
                self.submitted_alpha.set(settings.alpha());
            }
            result.map(|()| true)
        } else {
            let mut renderer = self.renderer.borrow_mut().take();
            if renderer.is_none() {
                // SAFETY: this is the caller-owned live HWND on its creating UI thread.
                renderer = Some(
                    unsafe { CompositionRenderer::new(hwnd.0 as usize, width, height) }
                        .map_err(crate::skins::native_error)?,
                );
            }
            let mut renderer = renderer.expect("composition target was created");
            let result = renderer
                .resize(width, height)
                .and_then(|()| renderer.draw(settings.dpi, draw))
                .map_err(crate::skins::native_error);
            if result.is_ok() {
                // Keep the visible frame and its opacity together if drawing the replacement fails.
                renderer.set_opacity(f32::from(settings.alpha()) / 255.0);
            }
            self.renderer.replace(Some(renderer));
            if result.is_ok() {
                self.submitted_alpha.set(settings.alpha());
            }
            result.map(|()| true)
        }
    }
}

fn present_layered(hwnd: HWND, surface: &Surface, alpha: u8) -> windows::core::Result<()> {
    use windows::Win32::{
        Foundation::{COLORREF, POINT, SIZE},
        Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION},
        UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    };
    let size = SIZE {
        cx: surface.width,
        cy: surface.height,
    };
    let origin = POINT::default();
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: the DIB, DC and all value pointers remain valid until the synchronous pixel copy ends.
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            None,
            None,
            Some(&raw const size),
            Some(surface.dc),
            Some(&raw const origin),
            COLORREF(0),
            Some(&raw const blend),
            ULW_ALPHA,
        )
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
            RENDER_MESSAGE => {
                s.render_queued.set(false);
                let _ = s.render_pending(hwnd);
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: validate the update region; actual drawing uses the composition surface.
                unsafe {
                    let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                    let _ = BeginPaint(hwnd, &raw mut paint);
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                s.request_render(hwnd);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                s.release_presenter();
                s.dirty.set(false);
                s.render_queued.set(false);
                // SAFETY: remove the callback pointer after releasing this HWND's presentation target.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            _ => {}
        }
    }
    // SAFETY: unhandled OS arguments are forwarded unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
