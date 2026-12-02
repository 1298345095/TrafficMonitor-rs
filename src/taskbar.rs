//! Owns one child view, its classic/native bridge lease and layout/recovery reconciliation.
#![allow(unsafe_code, reason = "audited UI-thread Win32 taskbar boundary")]
#![deny(unsafe_op_in_unsafe_fn)]

use crate::display_settings::{DisplayContent, MonitorItem};
use crate::graphics;
use crate::taskbar_appearance::{GraphHistory, TaskbarFont};
mod layout;
mod native_lease;
mod paint;
mod pointer;
mod ranking_area;
mod targets;
use native_lease::NativeLease;
use std::cell::{Cell, RefCell};
pub use targets::{TaskbarTargets, discover_targets};
const DISPLAY_COLUMNS: usize = MonitorItem::ALL.len();
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}
impl Axis {
    fn from_bounds(bounds: RECT) -> Result<Self, String> {
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        if width <= 0 || height <= 0 || width == height {
            return Err("taskbar orientation is empty or ambiguous".into());
        }
        Ok(if width > height {
            Self::Horizontal
        } else {
            Self::Vertical
        })
    }
    fn major(self, bounds: RECT) -> i32 {
        match self {
            Self::Horizontal => bounds.right - bounds.left,
            Self::Vertical => bounds.bottom - bounds.top,
        }
    }
    fn cross(self, bounds: RECT) -> i32 {
        match self {
            Self::Horizontal => bounds.bottom - bounds.top,
            Self::Vertical => bounds.right - bounds.left,
        }
    }
    fn end(self, bounds: RECT) -> i32 {
        match self {
            Self::Horizontal => bounds.right,
            Self::Vertical => bounds.bottom,
        }
    }
    fn with_end(self, mut bounds: RECT, end: i32) -> RECT {
        match self {
            Self::Horizontal => bounds.right = end,
            Self::Vertical => bounds.bottom = end,
        }
        bounds
    }
    fn with_start(self, mut bounds: RECT, start: i32) -> RECT {
        match self {
            Self::Horizontal => bounds.left = start,
            Self::Vertical => bounds.top = start,
        }
        bounds
    }
    fn trailing(
        self,
        baseline: RECT,
        visible: i32,
        ranking: i32,
    ) -> Result<(RECT, Option<RECT>, RECT), String> {
        let total = visible
            .checked_add(ranking)
            .ok_or("taskbar extent overflow")?;
        if visible <= 0 || ranking < 0 || self.major(baseline) <= total {
            return Err("taskbar has insufficient space for the monitor".into());
        }
        let end = self.end(baseline);
        let view = self.with_start(self.with_end(baseline, end - ranking), end - total);
        let area = (ranking > 0).then(|| self.with_start(baseline, end - ranking));
        let reserved = self.with_end(baseline, end - total);
        Ok((view, area, reserved))
    }
}
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, FillRect,
            GetStockObject, HBRUSH, HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY, ScreenToClient,
            StretchDIBits,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, GetDpiForWindow, GetWindowDpiAwarenessContext,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow,
                FindWindowExW, FindWindowW, GW_CHILD, GW_HWNDNEXT, GWLP_USERDATA, GetClientRect,
                GetParent, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
                GetWindowThreadProcessId, HTCLIENT, IDC_ARROW, IsChild, IsWindow, IsWindowVisible,
                LWA_ALPHA, LoadCursorW,
                PostMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
                SetCursor, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
                SetWindowTextW, ShowWindow, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
                WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_CHILD,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
            },
        },
    },
    core::{PCWSTR, w},
};

const CLASS: PCWSTR = w!("TrafficMonitorRs.Taskbar.v1");
/// Posted to the desktop controller with native `WM_CONTEXTMENU` screen coordinates in `lParam`.
pub const TASKBAR_MENU_MESSAGE: u32 = WM_APP + 2;
/// Posted to the desktop controller when the taskbar display is double-clicked.
pub const TASKBAR_OPEN_MESSAGE: u32 = WM_APP + 3;
/// Posted for a process row click: wParam 0 = upload, 1 = download.
pub const TASKBAR_PROCESS_MESSAGE: u32 = WM_APP + 4;

/// Actual native window state, in screen coordinates, for attachment diagnostics.
#[derive(Debug)]
pub struct AttachmentStatus {
    pub root: HWND,
    pub host_pid: u32,
    pub window: HWND,
    pub parent: HWND,
    pub view: RECT,
    pub dpi: u32,
    pub is_child: bool,
    pub visible: bool,
    pub text: String,
}

/// The observable result of checking the current taskbar environment.
#[derive(Debug, PartialEq, Eq)]
pub enum ReconcileOutcome {
    Unchanged,
    LayoutChanged,
    Recovered,
}

/// Whether cleanup could still identify and restore this view's exact reservation.
#[derive(Debug, PartialEq, Eq)]
pub enum DetachOutcome {
    Restored,
    LayoutChanged,
}

struct Font(graphics::Font);

struct RenderTarget {
    window: HWND,
    renderer: graphics::CompositionRenderer,
}

#[derive(Clone, Copy)]
struct HitLayout {
    geometry: paint::MeasuredLayout,
    items: [Option<MonitorItem>; DISPLAY_COLUMNS],
}

#[derive(Clone)]
struct SubmittedFrame {
    content: DisplayContent,
    history: GraphHistory,
    font: graphics::Font,
    dpi: u32,
    bounds: RECT,
    geometry: paint::MeasuredLayout,
    submission: u64,
}

/// An offscreen rendering of the last complete frame submitted to the compositor.
/// This observes application submission state, independently of desktop screen capture.
#[derive(Debug)]
pub struct TaskbarFrameImage {
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub submission: u64,
    pub text: String,
    /// Top-down premultiplied BGRA pixels.
    pub pixels: Vec<u8>,
}

struct DpiContext(DPI_AWARENESS_CONTEXT);

impl DpiContext {
    fn enter(context: DPI_AWARENESS_CONTEXT) -> Result<Self, String> {
        // SAFETY: changes only this calling thread and returns its previous context for restoration.
        let previous = unsafe { SetThreadDpiAwarenessContext(context) };
        if previous.0.is_null() {
            return Err(failure(
                "match taskbar DPI",
                windows::core::Error::from_thread(),
            ));
        }
        Ok(Self(previous))
    }
}

impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: restores only the current UI thread's saved awareness context.
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

struct ViewState {
    controller: HWND,
    input: Cell<HWND>,
    visual: Cell<HWND>,
    dirty: Cell<bool>,
    renderer: RefCell<Option<RenderTarget>>,
    hit_layout: Cell<Option<HitLayout>>,
    submitted: RefCell<Option<SubmittedFrame>>,
    submission: Cell<u64>,
    font: Font,
    font_spec: TaskbarFont,
    content: RefCell<DisplayContent>,
    graphs: RefCell<GraphHistory>,
    layout: Cell<paint::MeasuredLayout>,
}

/// This UI-thread-owned view never owns Explorer or its windows.
pub struct TaskbarDisplay {
    window: HWND,
    ranking_area: Option<ranking_area::RankingArea>,
    state: Box<ViewState>,
    root: HWND,
    parent: HWND,
    host_pid: u32,
    reservation: Reservation,
    dpi_context: DPI_AWARENESS_CONTEXT,
    dpi: u32,
    target_device: Option<crate::taskbar_target::TaskbarTarget>,
}

#[derive(Clone, Copy)]
enum Reservation {
    Classic(ClassicLease),
    Native(NativeLease),
}

#[derive(Clone, Copy)]
struct ClassicLease {
    buttons: HWND,
    parent_rect: RECT,
    original_buttons: RECT,
    reserved_buttons: RECT,
    reservation_active: bool,
    trailing_inset: i32,
    axis: Axis,
}

impl TaskbarDisplay {
    /// Attach to a usable classic taskbar or the observed native full-root bridge shape.
    /// Failures leave the desktop UI usable; native XAML occupancy needs host validation.
    ///
    /// # Errors
    /// Returns the failed operation when discovery, allocation, or geometry verification fails.
    pub fn attach(controller: HWND, content: DisplayContent) -> Result<Self, String> {
        // SAFETY: root discovery reads only window metadata.
        let root = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }
            .map_err(|e| failure("find taskbar", e))?;
        Self::attach_to(controller, content, root)
    }

    /// Attach the one owned view to an explicitly resolved primary or secondary root.
    /// # Errors
    /// Returns discovery, allocation or reservation failures without changing other taskbars.
    #[allow(
        clippy::too_many_lines,
        reason = "keep attachment operations in ownership order"
    )]
    pub fn attach_to(
        controller: HWND,
        content: DisplayContent,
        root: HWND,
    ) -> Result<Self, String> {
        if !targets::root_is_current(root) {
            return Err("selected taskbar root is no longer available".into());
        }
        if let Some(lease) = NativeLease::discover(root)? {
            return Self::attach_native(controller, content, lease);
        }
        // SAFETY: discovery reads system-owned window metadata; it never retains foreign pointers.
        let (root, parent, buttons) = unsafe {
            let parent = FindWindowExW(Some(root), None, w!("ReBarWindow32"), None)
                .or_else(|_| FindWindowExW(Some(root), None, w!("WorkerW"), None))
                .map_err(|e| {
                    failure(
                        &format!(
                            "find classic taskbar parent root={root:?} pid={}",
                            pid(root)
                        ),
                        e,
                    )
                })?;
            let buttons = FindWindowExW(Some(parent), None, w!("MSTaskSwWClass"), None)
                .or_else(|_| FindWindowExW(Some(parent), None, w!("MSTaskListWClass"), None))
                .map_err(|e| {
                    failure(
                        &format!(
                            "find task buttons root={root:?} parent={parent:?} pid={}",
                            pid(root)
                        ),
                        e,
                    )
                })?;
            (root, parent, buttons)
        };
        let host_pid = pid(root);
        if host_pid == 0 || pid(parent) != host_pid || pid(buttons) != host_pid {
            return Err("taskbar hierarchy belongs to different processes".into());
        }
        // SAFETY: enumerate direct children only. A visible sibling is a competing toolbar or
        // monitor; do not treat its already-reduced task-button width as an unreserved baseline.
        unsafe {
            let mut child = GetWindow(parent, GW_CHILD).ok();
            while let Some(window) = child {
                if window != buttons && IsWindowVisible(window).as_bool() {
                    return Err(format!(
                        "taskbar occupied by another visible child: hwnd={window:?}, pid={}, rect={:?}",
                        pid(window),
                        rect(window)?
                    ));
                }
                child = GetWindow(window, GW_HWNDNEXT).ok();
            }
        }
        // SAFETY: matching the parent's DPI context affects only this thread until guard drop.
        let dpi_context = unsafe { GetWindowDpiAwarenessContext(parent) };
        let _dpi_context = DpiContext::enter(dpi_context)?;
        let parent_rect = rect(parent)?;
        let original_buttons = rect(buttons)?;
        if original_buttons.left < parent_rect.left
            || original_buttons.right > parent_rect.right
            || original_buttons.top < parent_rect.top
            || original_buttons.bottom > parent_rect.bottom
            || original_buttons.right <= original_buttons.left
            || original_buttons.bottom <= original_buttons.top
        {
            return Err("task buttons have unsupported or empty geometry".into());
        }
        // SAFETY: DPI query reads a live discovered window. DirectWrite owns the font resources.
        let dpi = unsafe { GetDpiForWindow(parent) };
        let font_spec = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        let font = create_font(dpi, &font_spec)?;
        let axis = Axis::from_bounds(rect(root)?)?;
        let layout = measure(
            parent,
            &font.0,
            dpi,
            &content,
            axis,
            axis.cross(original_buttons),
        )?;
        let area_width =
            i32::from(content.ranking_area_width()) * i32::try_from(dpi).unwrap_or(96) / 96;
        let (view_rect, area, reserved_buttons) =
            axis.trailing(original_buttons, layout.extent, area_width)?;
        register_view_class()?;
        let text = wide(&content.text());
        let state = view_state(controller, font, font_spec, content, layout);
        let window = create_child(parent, view_rect, &state, &text)?;
        let display = Self {
            window,
            ranking_area: None,
            state,
            root,
            parent,
            host_pid,
            reservation: Reservation::Classic(ClassicLease {
                buttons,
                parent_rect,
                original_buttons,
                reserved_buttons,
                reservation_active: true,
                trailing_inset: axis.end(parent_rect) - axis.end(original_buttons),
                axis,
            }),
            dpi_context,
            dpi,
            target_device: targets::monitor_identity(root),
        };
        let mut display = display;
        display.layout_ranking_area(area)?;
        set_rect(buttons, parent, reserved_buttons)?;
        display.render_frame()?;
        // SAFETY: showing our own child does not activate or reposition Explorer.
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        display.sync_input()?;
        let status = display.status()?;
        if !status.is_child
            || !status.visible
            || status.view != view_rect
            || rect(buttons)? != reserved_buttons
        {
            return Err(format!("taskbar attachment geometry mismatch: {status:?}"));
        }
        Ok(display)
    }

    /// Retain new content without sampling. Reconciliation adapts the reserved space.
    ///
    /// # Errors
    /// Returns an error when the owned child is gone or Win32 cannot update its content.
    pub fn update(&self, content: DisplayContent) -> Result<(), String> {
        let changed = *self.state.content.borrow() != content;
        let text = wide(&content.text());
        if changed {
            if let Some(frame) = content.taskbar_frame() {
                self.state.graphs.borrow_mut().observe(frame);
            }
            self.state.content.replace(content);
            self.state.dirty.set(true);
        }
        if !self.owns_window() {
            return Err("taskbar child no longer exists".into());
        }
        if changed {
            // SAFETY: only this owner's child is updated; no RefCell borrow crosses native calls.
            unsafe {
                SetWindowTextW(self.window, PCWSTR(text.as_ptr()))
                    .map_err(|e| failure("update taskbar text", e))?;
                InvalidateRect(Some(self.window), None, false)
                    .ok()
                    .map_err(|e| failure("invalidate taskbar", e))?;
            }
        }
        self.sync_input()?;
        Ok(())
    }

    /// Submits a complete dirty frame after the controller finishes dispatching native messages.
    /// # Errors
    /// Returns drawing, target creation or owned-window lifetime failures.
    pub fn render_pending(&self) -> Result<(), String> {
        // SAFETY: reads the visibility of this state-bearing view, without sending messages.
        if self.owns_window() && unsafe { IsWindowVisible(self.window).as_bool() } {
            self.render_frame()?;
        }
        Ok(())
    }

    fn render_frame(&self) -> Result<(), String> {
        if !self.state.dirty.get() {
            return Ok(());
        }
        if !self.owns_window() || self.state.visual.get() != self.window {
            return Err("taskbar render target no longer belongs to this view".into());
        }
        // Clone completed data before COM/Win32 calls. Reentrant paint only marks another frame.
        let content = self.state.content.borrow().clone();
        let history = self.state.graphs.borrow().clone();
        let font = self.state.font.0.clone();
        let font_spec = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        if font_spec != self.state.font_spec {
            // The controller's existing layout reconciliation installs fonts and reserves space.
            return Ok(());
        }
        let mut client = RECT::default();
        // SAFETY: this view owns the HWND and the output RECT is initialized and local.
        unsafe { GetClientRect(self.window, &raw mut client) }
            .map_err(|error| failure("taskbar render bounds", error))?;
        let width = client.right - client.left;
        let height = client.bottom - client.top;
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let axis = self.state.layout.get().axis;
        let geometry = paint::measure_layout(
            &font,
            self.dpi,
            &content,
            axis,
            axis.cross(client),
        )?;
        if geometry.extent != axis.major(client) {
            // Preserve the last complete frame until the lease has accepted the new measured extent.
            return Ok(());
        }
        let previous = self.state.renderer.borrow_mut().take();
        let mut target = match previous {
            Some(target) if target.window == self.window => target,
            previous => {
                drop(previous);
                // SAFETY: this UI thread owns the live HWND for the complete target lifetime.
                RenderTarget {
                    window: self.window,
                    renderer: unsafe {
                        graphics::CompositionRenderer::new(self.window.0 as usize, width, height)
                    }?,
                }
            }
        };
        self.state.dirty.set(false);
        let result = target.renderer.resize(width, height).and_then(|()| {
            target.renderer.draw(self.dpi, |canvas| {
                paint::draw(
                    canvas,
                    client,
                    &font,
                    self.dpi,
                    geometry,
                    &content,
                    &history,
                    true,
                )
            })
        });
        if self.state.visual.get() != self.window || !self.owns_window() {
            self.state.dirty.set(true);
            return Err("taskbar child was destroyed during drawing".into());
        }
        match result {
            Ok(()) => {
                let mut items = [None; DISPLAY_COLUMNS];
                for (target, value) in items.iter_mut().zip(content.items()) {
                    *target = Some(value.item);
                }
                let submission = self.state.submission.get().wrapping_add(1);
                self.state.submission.set(submission);
                self.state.submitted.replace(Some(SubmittedFrame {
                    content,
                    history,
                    font,
                    dpi: self.dpi,
                    bounds: client,
                    geometry,
                    submission,
                }));
                self.state.hit_layout.set(Some(HitLayout { geometry, items }));
                self.state.renderer.replace(Some(target));
                Ok(())
            }
            Err(error) => {
                self.state.dirty.set(true);
                // The renderer retains the last complete front surface while a candidate fails.
                // Keep that target alive and retry the dirty frame after the next dispatch.
                self.state.renderer.replace(Some(target));
                Err(error)
            }
        }
    }

    /// Renders the last successfully submitted observation into an independent BGRA bitmap.
    /// This does not consume a new sample or change the window's pending/committed frame.
    /// # Errors
    /// Returns an absent committed frame or offscreen resource/drawing failure.
    pub fn render_submitted_frame(&self) -> Result<TaskbarFrameImage, String> {
        let submitted = self
            .state
            .submitted
            .borrow()
            .clone()
            .ok_or("taskbar has no submitted frame")?;
        let width = submitted.bounds.right - submitted.bounds.left;
        let height = submitted.bounds.bottom - submitted.bounds.top;
        let pixels = graphics::render_offscreen(width, height, submitted.dpi, |canvas| {
            paint::draw(
                canvas,
                submitted.bounds,
                &submitted.font,
                submitted.dpi,
                submitted.geometry,
                &submitted.content,
                &submitted.history,
                true,
            )
        })?;
        Ok(TaskbarFrameImage {
            width,
            height,
            dpi: submitted.dpi,
            submission: submitted.submission,
            text: submitted.content.text(),
            pixels,
        })
    }

    fn release_render_target(&self) {
        let target = self.state.renderer.borrow_mut().take();
        drop(target);
        self.state.dirty.set(true);
    }

    /// Read actual parentage, text and geometry, rather than treating a successful API call as attachment.
    ///
    /// # Errors
    /// Returns an error when the owned child has been destroyed or its geometry cannot be read.
    pub fn status(&self) -> Result<AttachmentStatus, String> {
        if !self.owns_window() {
            return Err("taskbar child no longer exists".into());
        }
        let _dpi_context = DpiContext::enter(self.dpi_context)?;
        let mut text = [0_u16; 1024];
        // SAFETY: our own window remains associated with this state; outputs are stack-owned buffers.
        let (length, parent, dpi, is_child) = unsafe {
            (
                GetWindowTextW(self.window, &mut text),
                GetParent(self.window).map_err(|e| failure("read parent", e))?,
                GetDpiForWindow(self.window),
                IsChild(self.parent, self.window).as_bool(),
            )
        };
        Ok(AttachmentStatus {
            root: self.root,
            host_pid: self.host_pid,
            window: self.window,
            parent,
            view: rect(self.window)?,
            dpi,
            is_child,
            // SAFETY: ownership was checked at entry; this reads visibility metadata only.
            visible: unsafe { IsWindowVisible(self.window).as_bool() },
            text: String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)]),
        })
    }

    /// The separately owned transparent ranking entry, when enabled and still alive.
    #[must_use]
    pub fn ranking_area(&self) -> Option<HWND> {
        self.ranking_area
            .as_ref()
            .and_then(ranking_area::RankingArea::hwnd)
    }
    fn layout_ranking_area(&mut self, bounds: Option<RECT>) -> Result<bool, String> {
        let Some(bounds) = bounds else {
            return Ok(self.ranking_area.take().is_some());
        };
        if let Some(window) = self.ranking_area() {
            // SAFETY: metadata query verifies the owned child's original parent.
            if unsafe { GetParent(window).ok() } == Some(self.parent) {
                let changed = rect(window)? != bounds;
                set_rect(window, self.parent, bounds)?;
                return Ok(changed);
            }
        }
        self.ranking_area = None;
        self.ranking_area = Some(ranking_area::RankingArea::create(
            self.parent,
            self.state.controller,
            bounds,
            matches!(self.reservation, Reservation::Classic(_)),
        )?);
        Ok(true)
    }

    /// Reconcile the current host bounds and DPI, or reconstruct a destroyed taskbar view.
    /// Call on the UI thread at a bounded interval and after shell/environment notifications.
    ///
    /// # Errors
    /// Returns a discovery/layout failure while retaining the last monitor snapshot for retry.
    pub fn reconcile(&mut self) -> Result<ReconcileOutcome, String> {
        let root = if targets::is_primary(self.root) || !targets::root_is_current(self.root) {
            // SAFETY: primary discovery reads only metadata on this UI thread's desktop.
            unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }
                .map_err(|e| failure("find taskbar", e))?
        } else {
            self.root
        };
        self.reconcile_to(root)
    }

    /// Release the old reservation before creating the one effective view on another root.
    /// # Errors
    /// Returns cleanup or attachment failures; the caller can retry with freshly resolved targets.
    pub fn reconcile_to(&mut self, root: HWND) -> Result<ReconcileOutcome, String> {
        if self.root != root || !targets::root_is_current(self.root) {
            return self.rebuild_on(root);
        }
        self.reconcile_host()
    }

    /// Resolve a saved target while retaining a proved, connected host through temporary hiding.
    /// A removed device, changed preference or replaced host still uses the fresh target inventory.
    #[must_use]
    pub fn resolve_root(
        &self,
        inventory: &TaskbarTargets,
        requested: &crate::taskbar_target::TaskbarTargetPreference,
    ) -> HWND {
        // Lease rectangles were captured in the selected host's coordinate context. A
        // controller with another awareness must not compare DPI-virtualized bounds to them.
        let context = DpiContext::enter(self.dpi_context);
        // SAFETY: only metadata and the owned child's state identity are checked.
        let witness = context.is_ok()
            && self.owns_window()
            && unsafe { GetParent(self.window).ok() } == Some(self.parent);
        let proven = witness
            && match self.reservation {
                Reservation::Native(lease) => lease.geometry_owned(),
                Reservation::Classic(lease) => {
                    let current = rect(self.parent).ok();
                    targets::root_is_current(self.root)
                        && pid(self.root) == self.host_pid
                        && pid(self.parent) == self.host_pid
                        && pid(lease.buttons) == self.host_pid
                        && unsafe { GetParent(self.parent).ok() } == Some(self.root)
                        && unsafe { GetParent(lease.buttons).ok() } == Some(self.parent)
                        && current.is_some_and(|parent| {
                            same_size(parent, lease.parent_rect)
                                && rect(lease.buttons).ok()
                                    == Some(translated(
                                        lease.reserved_buttons,
                                        lease.parent_rect,
                                        parent,
                                    ))
                        })
                }
            };
        inventory.root_for_existing(
            requested,
            self.target_device
                .as_ref()
                .filter(|_| proven)
                .map(|device| (device, self.root)),
        )
    }

    fn rebuild_on(&mut self, root: HWND) -> Result<ReconcileOutcome, String> {
        self.try_detach()?;
        let content = self.state.content.borrow().clone();
        let next = Self::attach_to(self.state.controller, content, root)?;
        next.state
            .graphs
            .replace(self.state.graphs.borrow().clone());
        next.state.dirty.set(true);
        *self = next;
        Ok(ReconcileOutcome::Recovered)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep host validation and geometry writes together"
    )]
    fn reconcile_host(&mut self) -> Result<ReconcileOutcome, String> {
        let Reservation::Classic(mut lease) = self.reservation else {
            return self.reconcile_native();
        };
        // SAFETY: these are handle/ancestry queries, without foreign pointers or mutations.
        let same_host = unsafe {
            targets::root_is_current(self.root)
                && GetParent(self.parent).ok() == Some(self.root)
                && GetParent(lease.buttons).ok() == Some(self.parent)
        } && pid(self.root) == self.host_pid
            && pid(self.parent) == self.host_pid
            && pid(lease.buttons) == self.host_pid;
        if !same_host {
            return self.rebuild_on(self.root);
        }
        // A child can be destroyed/reparented while the existing shell reservation stays intact.
        // Rebuild only our view in that strip; attaching again would subtract the width twice.
        // SAFETY: ownership is checked separately from the foreign host identity above.
        let recreate =
            !self.owns_window() || unsafe { GetParent(self.window).ok() } != Some(self.parent);
        let _dpi_context = DpiContext::enter(self.dpi_context)?;
        let parent_rect = rect(self.parent)?;
        if Axis::from_bounds(rect(self.root)?)? != lease.axis {
            return self.rebuild_on(self.root);
        }
        let current_buttons = rect(lease.buttons)?;
        // SAFETY: the host identity was checked above; only DPI metadata is read.
        let dpi = unsafe { GetDpiForWindow(self.parent) };
        let font_spec = self
            .state
            .content
            .borrow()
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        let font = if dpi == self.dpi && font_spec == self.state.font_spec {
            None
        } else {
            Some(create_font(dpi, &font_spec)?)
        };
        let layout = match measure(
            self.parent,
            &font.as_ref().unwrap_or(&self.state.font).0,
            dpi,
            &self.state.content.borrow(),
            lease.axis,
            lease.axis.cross(current_buttons),
        ) {
            Ok(layout) => layout,
            Err(error) => {
                self.show_owned(false);
                return Err(error);
            }
        };
        self.state.layout.set(layout);
        let area_width = i32::from(self.state.content.borrow().ranking_area_width())
            * i32::try_from(dpi).unwrap_or(96)
            / 96;
        let baseline = lease.axis.with_end(
            current_buttons,
            lease.axis.end(parent_rect) - lease.trailing_inset,
        );
        if baseline.left < parent_rect.left
            || baseline.top < parent_rect.top
            || baseline.bottom > parent_rect.bottom
            || baseline.bottom <= baseline.top
            || baseline.right > parent_rect.right
            || baseline.right <= baseline.left
        {
            return Err("taskbar has insufficient or unsupported layout space".into());
        }
        let (view, area, reserved) = lease.axis.trailing(baseline, layout.extent, area_width)?;
        // Detect an occupant even when the shell has not yet adjusted button geometry.
        ensure_exclusive(
            self.parent,
            lease.buttons,
            self.owns_window().then_some(self.window),
            self.ranking_area(),
            self.input_window(),
        )?;
        let area_changed = self.layout_ranking_area(area)?;
        if recreate {
            self.release_render_target();
            if self.owns_window() {
                // SAFETY: a reparented child still carrying our state must be destroyed before reuse.
                unsafe { DestroyWindow(self.window) }
                    .map_err(|e| failure("destroy reparented taskbar child", e))?;
            }
            let text = wide(&self.state.content.borrow().text());
            self.window = create_child(self.parent, view, &self.state, &text)?;
        }
        if parent_rect == lease.parent_rect
            && !area_changed
            && current_buttons == reserved
            && rect(self.window)? == view
            && dpi == self.dpi
            && font.is_none()
            // SAFETY: the owned child identity and host generation were checked above.
            && unsafe { IsWindowVisible(self.window).as_bool() }
        {
            return Ok(if self.sync_input()? {
                ReconcileOutcome::LayoutChanged
            } else {
                ReconcileOutcome::Unchanged
            });
        }
        // Recheck competing native children on environment changes, before reserving any space.
        if let Some(font) = font {
            self.state.font = font;
            self.state.font_spec = font_spec;
        }
        lease.original_buttons = baseline;
        lease.parent_rect = parent_rect;
        lease.reserved_buttons = reserved;
        self.dpi = dpi;
        self.reservation = Reservation::Classic(lease);
        if current_buttons != reserved {
            set_rect(lease.buttons, self.parent, reserved)?;
        }
        set_rect(self.window, self.parent, view)?;
        self.state.dirty.set(true);
        // SAFETY: our live owned view is shown without activating Explorer and then repainted.
        unsafe {
            self.show_owned(true);
            let _ = InvalidateRect(Some(self.window), None, false);
        }
        self.sync_input()?;
        if rect(lease.buttons)? != reserved || self.status()?.view != view {
            return Err("taskbar layout verification failed".into());
        }
        Ok(if recreate {
            ReconcileOutcome::Recovered
        } else {
            ReconcileOutcome::LayoutChanged
        })
    }

    fn owns_window(&self) -> bool {
        // SAFETY: metadata reads do not dereference a possibly stale foreign handle. The unique state
        // address distinguishes our child from a recycled HWND before any mutation or destruction.
        unsafe {
            IsWindow(Some(self.window)).as_bool()
                && GetWindowLongPtrW(self.window, GWLP_USERDATA)
                    == (&raw const *self.state) as isize
        }
    }

    /// Destroy the owned view and restore its reservation only while the original host still owns it.
    ///
    /// # Errors
    /// Returns a Win32 operation error if destroying the view or restoring its space fails.
    pub fn detach(mut self) -> Result<DetachOutcome, String> {
        self.cleanup(false)
    }

    /// Release for a target/visibility change while retaining this owner on failure.
    /// # Errors
    /// A failed old release leaves the lease and any live witness available for retry.
    pub fn try_detach(&mut self) -> Result<DetachOutcome, String> {
        self.cleanup(true)
    }

    fn cleanup(&mut self, retry_release: bool) -> Result<DetachOutcome, String> {
        let Reservation::Classic(mut lease) = self.reservation else {
            return self.cleanup_native(retry_release);
        };
        let context = DpiContext::enter(self.dpi_context);
        // A live child carrying this owner's unique state and the original ancestry is the
        // generation witness. HWND/PID equality alone cannot distinguish recycled shell handles.
        // SAFETY: only window metadata is read before deciding whether any host can be modified.
        let owns_generation =
            self.owns_window() && unsafe { GetParent(self.window).ok() } == Some(self.parent);
        // SAFETY: identity/ancestry reads do not dereference any foreign pointer.
        let same_host = unsafe {
            GetParent(self.parent).ok() == Some(self.root)
                && GetParent(lease.buttons).ok() == Some(self.parent)
        };
        let restoration = if let Err(error) = &context {
            Err(error.clone())
        } else {
            let current_parent = rect(self.parent).ok();
            let parent = current_parent.unwrap_or(lease.parent_rect);
            let reserved = translated(lease.reserved_buttons, lease.parent_rect, parent);
            let original = translated(lease.original_buttons, lease.parent_rect, parent);
            let owns_strip = lease.reservation_active
                && current_parent.is_some()
                && same_host
                && pid(self.root) == self.host_pid
                && pid(self.parent) == self.host_pid
                && pid(lease.buttons) == self.host_pid
                && same_size(parent, lease.parent_rect)
                && rect(lease.buttons).ok() == Some(reserved);
            if owns_strip && owns_generation {
                // A host can veto SetWindowPos without failing the API call. Verify release
                // while the original witness is still alive, before permitting a new root.
                set_rect(lease.buttons, self.parent, original).and_then(|()| {
                    if rect(self.parent)? != parent || rect(lease.buttons)? != original {
                        return Err(
                            "classic taskbar reservation restoration verification failed".into(),
                        );
                    }
                    Ok(DetachOutcome::Restored)
                })
            } else if owns_strip && retry_release {
                Err("old classic taskbar reservation still exists without its owned witness".into())
            } else {
                Ok(DetachOutcome::LayoutChanged)
            }
        };
        if retry_release && restoration.is_err() {
            // The desktop retains this owner after a reconcile error. Keep its live Box/witness
            // and active lease so the next target-switch attempt must retry the old release.
            return restoration;
        }
        lease.reservation_active = false;
        self.reservation = Reservation::Classic(lease);
        self.destroy_input()?;
        self.ranking_area = None;
        self.release_render_target();
        if self.owns_window() {
            // SAFETY: destroy our own state-bearing child even if an external actor reparented it.
            // It must never outlive the Box containing the callback's font/controller state.
            unsafe { DestroyWindow(self.window) }
                .map_err(|e| failure("destroy taskbar child", e))?;
        }
        restoration
    }
}

impl Drop for TaskbarDisplay {
    fn drop(&mut self) {
        // Final disposal must destroy state-bearing windows even if host restoration fails.
        let _ = self.cleanup(false);
    }
}

fn failure(operation: &str, error: impl std::fmt::Display) -> String {
    format!("{operation}: {error}")
}
fn register_view_class() -> Result<(), String> {
    // SAFETY: static class/callback values and borrowed module remain valid through all views.
    unsafe {
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(view_proc),
            hInstance: HINSTANCE(GetModuleHandleW(None).map_err(|e| failure("module", e))?.0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&raw const class) == 0 {
            let error = windows::core::Error::from_thread();
            if error.code() != windows::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(failure("register taskbar class", error));
            }
        }
    }
    Ok(())
}
fn view_state(
    controller: HWND,
    font: Font,
    font_spec: TaskbarFont,
    content: DisplayContent,
    layout: paint::MeasuredLayout,
) -> Box<ViewState> {
    let mut graphs = GraphHistory::default();
    if let Some(frame) = content.taskbar_frame() {
        graphs.observe(frame);
    }
    Box::new(ViewState {
        controller,
        input: Cell::new(HWND::default()),
        visual: Cell::new(HWND::default()),
        dirty: Cell::new(true),
        renderer: RefCell::new(None),
        hit_layout: Cell::new(None),
        submitted: RefCell::new(None),
        submission: Cell::new(0),
        font,
        font_spec,
        content: RefCell::new(content),
        graphs: RefCell::new(graphs),
        layout: Cell::new(layout),
    })
}
fn transparent_background(content: &DisplayContent) -> bool {
    content.taskbar_frame().is_some_and(|frame| {
        frame
            .appearance
            .resolved_colors(frame.theme)
            .is_background_transparent()
    })
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn pid(window: HWND) -> u32 {
    let mut value = 0;
    // SAFETY: outputs only the process ID; no foreign process memory is read.
    unsafe {
        GetWindowThreadProcessId(window, Some(&raw mut value));
    }
    value
}
fn rect(window: HWND) -> Result<RECT, String> {
    let mut value = RECT::default();
    // SAFETY: Win32 validates the handle and writes to a valid output buffer.
    unsafe { GetWindowRect(window, &raw mut value) }.map_err(|e| failure("window rectangle", e))?;
    Ok(value)
}
fn same_size(a: RECT, b: RECT) -> bool {
    a.right - a.left == b.right - b.left && a.bottom - a.top == b.bottom - b.top
}
fn translated(value: RECT, from: RECT, to: RECT) -> RECT {
    let dx = to.left - from.left;
    let dy = to.top - from.top;
    RECT {
        left: value.left + dx,
        right: value.right + dx,
        top: value.top + dy,
        bottom: value.bottom + dy,
    }
}
fn client_origin(parent: HWND, x: i32, y: i32) -> Result<POINT, String> {
    let mut point = POINT { x, y };
    // SAFETY: input/output point is valid and converted from screen to parent client coordinates.
    unsafe { ScreenToClient(parent, &raw mut point) }
        .ok()
        .map_err(|e| failure("parent coordinates", e))?;
    Ok(point)
}
fn set_rect(window: HWND, parent: HWND, value: RECT) -> Result<(), String> {
    let origin = client_origin(parent, value.left, value.top)?;
    // SAFETY: the caller validated the hierarchy; no foreign state pointers are passed or retained.
    unsafe {
        SetWindowPos(
            window,
            None,
            origin.x,
            origin.y,
            value.right - value.left,
            value.bottom - value.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    }
    .map_err(|e| failure("set task-button reservation", e))
}
fn create_child(parent: HWND, view: RECT, state: &ViewState, text: &[u16]) -> Result<HWND, String> {
    let origin = client_origin(parent, view.left, view.top)?;
    // SAFETY: the module remains loaded, state is boxed by the caller, and text is copied by Win32.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|e| failure("module", e))?.0);
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            PCWSTR(text.as_ptr()),
            WS_CHILD,
            origin.x,
            origin.y,
            view.right - view.left,
            view.bottom - view.top,
            Some(parent),
            None,
            Some(instance),
            Some((&raw const *state).cast()),
        )
    }
    .map_err(|e| failure("create taskbar child", e))
    .inspect(|window| {
        state.visual.set(*window);
        state.dirty.set(true);
    })
}
fn ensure_exclusive(
    parent: HWND,
    buttons: HWND,
    own: Option<HWND>,
    area: Option<HWND>,
    input: Option<HWND>,
) -> Result<(), String> {
    // SAFETY: only direct-child metadata is inspected; no foreign pointers are dereferenced.
    unsafe {
        let mut child = GetWindow(parent, GW_CHILD).ok();
        while let Some(window) = child {
            if window != buttons
                && Some(window) != own
                && Some(window) != area
                && Some(window) != input
                && IsWindowVisible(window).as_bool()
            {
                return Err(format!(
                    "taskbar occupied by another visible child: {window:?}"
                ));
            }
            child = GetWindow(window, GW_HWNDNEXT).ok();
        }
    }
    Ok(())
}
fn create_font(_dpi: u32, description: &TaskbarFont) -> Result<Font, String> {
    graphics::Font::new(
        &description.face,
        f32::from(description.points) * 96.0 / 72.0,
        description.style,
    )
    .map(Font)
}

fn measure(
    _parent: HWND,
    font: &graphics::Font,
    dpi: u32,
    content: &DisplayContent,
    axis: Axis,
    cross: i32,
) -> Result<paint::MeasuredLayout, String> {
    paint::measure_layout(font, dpi, content, axis, cross)
}

/// Renders the same DirectWrite/Direct2D taskbar frame into an opaque preview bitmap.
/// # Errors
/// Returns font, measurement, bitmap allocation or drawing failures.
pub fn render_preview(
    width: i32,
    height: i32,
    dpi: u32,
    content: &DisplayContent,
    history: &GraphHistory,
) -> Result<Vec<u8>, String> {
    let description = content
        .taskbar_frame()
        .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
    let font = create_font(dpi, &description)?;
    let layout = paint::measure_layout(&font.0, dpi, content, Axis::Horizontal, height)?;
    let bounds = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    graphics::render_offscreen(width, height, dpi, |canvas| {
        paint::draw(canvas, bounds, &font.0, dpi, layout, content, history, false)
    })
}

/// Copies a modern-rendered taskbar preview into an existing native settings control's DC.
/// # Errors
/// Returns font, measurement, drawing or bitmap-copy failures.
pub fn draw_preview(
    dc: HDC,
    bounds: RECT,
    dpi: u32,
    content: &DisplayContent,
    history: &GraphHistory,
) -> Result<(), String> {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let pixels = render_preview(width, height, dpi, content, history)?;
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).expect("header fits DWORD"),
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the caller owns the target DC; the top-down BGRA pixels and header remain live
    // throughout this synchronous copy. Text and graph rendering already completed in Direct2D.
    let copied = unsafe {
        StretchDIBits(
            dc,
            bounds.left,
            bounds.top,
            width,
            height,
            0,
            0,
            width,
            height,
            Some(pixels.as_ptr().cast()),
            &raw const bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    if copied == 0 || copied == -1 {
        return Err("copy modern taskbar preview failed".into());
    }
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "keep child mouse dispatch and paint invalidation together"
)]
unsafe extern "system" fn view_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if set_client_cursor(message, lp) {
        return LRESULT(1);
    }
    if message == WM_NCCREATE {
        // SAFETY: Windows supplies CREATESTRUCTW with the stable boxed state passed at creation.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: this pointer is only populated while its Box owner remains alive.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ViewState;
    if !pointer.is_null() {
        // SAFETY: the stable Box owns the state until all of its native children are destroyed.
        let state = unsafe { &*pointer };
        match message {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                let packed = lp.0.to_le_bytes();
                let x = i32::from(i16::from_le_bytes([packed[0], packed[1]]));
                let y = i32::from(i16::from_le_bytes([packed[2], packed[3]]));
                let mut client = RECT::default();
                // SAFETY: this live child owns the client rectangle output.
                if unsafe { GetClientRect(hwnd, &raw mut client) }.is_ok()
                    && x >= 0
                    && y >= 0
                    && y < client.bottom
                {
                    if let Some(hit) = state.hit_layout.get() {
                        for (index, area) in hit.geometry.items.iter().enumerate() {
                            if x >= area.left && x < area.right && y >= area.top && y < area.bottom {
                                let direction = match hit.items[index] {
                                    Some(MonitorItem::ProcessUpload) => Some(0),
                                    Some(MonitorItem::ProcessDownload) => Some(1),
                                    _ => None,
                                };
                                if let Some(direction) = direction {
                                    // SAFETY: asynchronous scalar action carries no borrowed data.
                                    if message == WM_LBUTTONUP {
                                        let _ = unsafe {
                                            PostMessageW(
                                                Some(state.controller),
                                                TASKBAR_PROCESS_MESSAGE,
                                                WPARAM(direction),
                                                LPARAM(0),
                                            )
                                        };
                                    }
                                    return LRESULT(0);
                                }
                                break;
                            }
                        }
                    }
                }
                if message == WM_LBUTTONDBLCLK {
                    // SAFETY: only non-process monitor rows dispatch a host shortcut.
                    let _ = unsafe {
                        PostMessageW(Some(state.controller), TASKBAR_OPEN_MESSAGE, WPARAM(0), lp)
                    };
                }
                return LRESULT(0);
            }
            WM_CONTEXTMENU => {
                let action = TASKBAR_MENU_MESSAGE;
                // SAFETY: posting an action carries no borrowed pointer and lets the controller own
                // its modal menu and exit lifetime. The child never starts a nested menu loop.
                let _ = unsafe { PostMessageW(Some(state.controller), action, WPARAM(0), lp) };
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: BeginPaint/EndPaint validate the HWND's update region. Composition drawing
                // runs after dispatch, including when Explorer synchronously requests paint in layout.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let _ = BeginPaint(hwnd, &raw mut paint);
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                state.dirty.set(true);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                if state.visual.get() == hwnd {
                    state.visual.set(HWND::default());
                    state.hit_layout.set(None);
                    state.submitted.borrow_mut().take();
                    state.dirty.set(true);
                    let target = state.renderer.borrow_mut().take();
                    drop(target);
                }
                pointer::view_destroyed(state, hwnd);
                // SAFETY: clear ownership identity before the HWND can be recycled.
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: forwards OS-supplied message arguments unchanged; child destruction never posts quit.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

fn set_client_cursor(message: u32, parameter: LPARAM) -> bool {
    const HIT_TEST_MASK: isize = 0xffff;
    if message != WM_SETCURSOR
        || parameter.0 & HIT_TEST_MASK != isize::try_from(HTCLIENT).expect("hit-test code fits")
    {
        return false;
    }
    // SAFETY: WM_SETCURSOR identifies this owned client's pointer. The stock cursor is borrowed.
    // DefWindowProc asks the parent first, which can otherwise impose Explorer's startup cursor.
    unsafe {
        if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
            SetCursor(Some(cursor));
            return true;
        }
    }
    false
}
