//! Owns one native child view, its `StartAllBack` reservation and layout/recovery reconciliation.
#![allow(unsafe_code, reason = "audited UI-thread Win32 taskbar boundary")]
#![deny(unsafe_op_in_unsafe_fn)]

use crate::display_settings::{DisplayContent, MonitorItem};
mod ranking_area;
use std::cell::{Cell, RefCell};
const DISPLAY_COLUMNS: usize = MonitorItem::ALL.len().div_ceil(2);
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
            DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject,
            DrawTextW, EndPaint, FillRect, GetDC, GetStockObject, GetTextExtentPoint32W, HBRUSH,
            HFONT, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, ScreenToClient,
            SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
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
                GetWindowThreadProcessId, IsChild, IsWindow, IsWindowVisible, LWA_ALPHA,
                PostMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
                SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
                ShowWindow, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE,
                WM_NCDESTROY, WM_PAINT, WNDCLASSW, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE,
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

struct Font(HFONT);

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: the owned font is no longer selected into a DC or used by a window.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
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
    font: Font,
    content: RefCell<DisplayContent>,
    column_widths: Cell<[i32; DISPLAY_COLUMNS]>,
}

/// This UI-thread-owned view never owns Explorer or its windows.
pub struct TaskbarDisplay {
    window: HWND,
    ranking_area: Option<ranking_area::RankingArea>,
    state: Box<ViewState>,
    root: HWND,
    parent: HWND,
    buttons: HWND,
    host_pid: u32,
    parent_rect: RECT,
    original_buttons: RECT,
    reserved_buttons: RECT,
    reservation_active: bool,
    dpi_context: DPI_AWARENESS_CONTEXT,
    dpi: u32,
    right_inset: i32,
}

impl TaskbarDisplay {
    /// Attach once to the current classic taskbar. Failures leave the desktop UI usable.
    ///
    /// # Errors
    /// Returns the failed operation when discovery, allocation, or geometry verification fails.
    #[allow(
        clippy::too_many_lines,
        reason = "keep attachment allocation, reservation, and verification in lifetime order"
    )]
    pub fn attach(controller: HWND, content: DisplayContent) -> Result<Self, String> {
        // SAFETY: discovery reads system-owned window metadata; it never retains foreign pointers.
        let (root, parent, buttons) = unsafe {
            let root =
                FindWindowW(w!("Shell_TrayWnd"), None).map_err(|e| failure("find taskbar", e))?;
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
        // SAFETY: DPI query reads a live discovered window. GDI creates a separately owned font.
        let dpi = unsafe { GetDpiForWindow(parent) };
        let height = i32::try_from(dpi / 8).map_err(|e| failure("font DPI", e))?;
        let font = Font(unsafe {
            CreateFontW(
                -height.max(1),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        });
        if font.0.is_invalid() {
            return Err(failure(
                "create taskbar font",
                windows::core::Error::from_thread(),
            ));
        }
        let column_widths = measure(parent, font.0, dpi, &content)?;
        let visible_width: i32 = column_widths.iter().sum();
        let area_width =
            i32::from(content.ranking_area_width()) * i32::try_from(dpi).unwrap_or(96) / 96;
        let width = visible_width + area_width;
        if original_buttons.right - original_buttons.left <= width {
            return Err("taskbar has insufficient space for the monitor".into());
        }
        // SAFETY: the module handle remains valid for the lifetime of the registered class.
        let instance = HINSTANCE(
            unsafe { GetModuleHandleW(None) }
                .map_err(|e| failure("module", e))?
                .0,
        );
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(view_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: registration stores static class/callback values. Reusing our class is expected.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            let error = windows::core::Error::from_thread();
            if error.code() != windows::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(failure("register taskbar class", error));
            }
        }
        let text = wide(&content.text());
        let state = Box::new(ViewState {
            controller,
            font,
            content: RefCell::new(content),
            column_widths: Cell::new(column_widths),
        });
        let view_rect = RECT {
            left: original_buttons.right - width,
            right: original_buttons.right - area_width,
            ..original_buttons
        };
        let window = create_child(parent, view_rect, &state, &text)?;
        let reserved_buttons = RECT {
            right: view_rect.left,
            ..original_buttons
        };
        let display = Self {
            window,
            ranking_area: None,
            state,
            root,
            parent,
            buttons,
            host_pid,
            parent_rect,
            original_buttons,
            reserved_buttons,
            reservation_active: true,
            dpi_context,
            dpi,
            right_inset: parent_rect.right - original_buttons.right,
        };
        let mut display = display;
        display.layout_ranking_area((area_width > 0).then_some(RECT {
            left: view_rect.right,
            right: original_buttons.right,
            ..view_rect
        }))?;
        // SAFETY: our child has its own opaque redirected surface; this prevents the shell's
        // composited taskbar background from interpreting GDI text pixels as transparent.
        unsafe { SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA) }
            .map_err(|e| failure("set taskbar opacity", e))?;
        set_rect(buttons, parent, reserved_buttons)?;
        // SAFETY: showing our own child does not activate or reposition Explorer.
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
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
        let text = wide(&content.text());
        self.state.content.replace(content);
        if !self.owns_window() {
            return Err("taskbar child no longer exists".into());
        }
        // SAFETY: only this owner's child is updated; the text buffer lasts through the call.
        unsafe {
            SetWindowTextW(self.window, PCWSTR(text.as_ptr()))
                .map_err(|e| failure("update taskbar text", e))?;
            InvalidateRect(Some(self.window), None, false)
                .ok()
                .map_err(|e| failure("invalidate taskbar", e))?;
        }
        Ok(())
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
        )?);
        Ok(true)
    }

    /// Reconcile the current host bounds and DPI, or reconstruct a destroyed taskbar view.
    /// Call on the UI thread at a bounded interval and after shell/environment notifications.
    ///
    /// # Errors
    /// Returns a discovery/layout failure while retaining the last monitor snapshot for retry.
    #[allow(
        clippy::too_many_lines,
        reason = "keep host validation, content sizing and reservation updates in lifetime order"
    )]
    pub fn reconcile(&mut self) -> Result<ReconcileOutcome, String> {
        // SAFETY: these are handle/ancestry queries, without foreign pointers or mutations.
        let same_host = unsafe {
            FindWindowW(w!("Shell_TrayWnd"), None).ok() == Some(self.root)
                && GetParent(self.parent).ok() == Some(self.root)
                && GetParent(self.buttons).ok() == Some(self.parent)
        } && pid(self.root) == self.host_pid
            && pid(self.parent) == self.host_pid
            && pid(self.buttons) == self.host_pid;
        if !same_host {
            self.cleanup()?;
            let content = self.state.content.borrow().clone();
            let next = Self::attach(self.state.controller, content)?;
            *self = next;
            return Ok(ReconcileOutcome::Recovered);
        }
        // A child can be destroyed/reparented while the existing shell reservation stays intact.
        // Rebuild only our view in that strip; attaching again would subtract the width twice.
        // SAFETY: ownership is checked separately from the foreign host identity above.
        let recreate =
            !self.owns_window() || unsafe { GetParent(self.window).ok() } != Some(self.parent);
        let _dpi_context = DpiContext::enter(self.dpi_context)?;
        let parent_rect = rect(self.parent)?;
        let current_buttons = rect(self.buttons)?;
        // SAFETY: the host identity was checked above; only DPI metadata is read.
        let dpi = unsafe { GetDpiForWindow(self.parent) };
        let font = if dpi == self.dpi {
            None
        } else {
            Some(create_font(dpi)?)
        };
        let column_widths = measure(
            self.parent,
            font.as_ref().unwrap_or(&self.state.font).0,
            dpi,
            &self.state.content.borrow(),
        )?;
        self.state.column_widths.set(column_widths);
        let visible_width: i32 = column_widths.iter().sum();
        let area_width = i32::from(self.state.content.borrow().ranking_area_width())
            * i32::try_from(dpi).unwrap_or(96)
            / 96;
        let width = visible_width + area_width;
        let baseline = RECT {
            right: parent_rect.right - self.right_inset,
            ..current_buttons
        };
        if baseline.left < parent_rect.left
            || baseline.top < parent_rect.top
            || baseline.bottom > parent_rect.bottom
            || baseline.bottom <= baseline.top
            || baseline.right - baseline.left <= width
        {
            return Err("taskbar has insufficient or unsupported layout space".into());
        }
        let view = RECT {
            left: baseline.right - width,
            right: baseline.right - area_width,
            ..baseline
        };
        let reserved = RECT {
            right: view.left,
            ..baseline
        };
        // Detect an occupant even when the shell has not yet adjusted button geometry.
        ensure_exclusive(
            self.parent,
            self.buttons,
            self.owns_window().then_some(self.window),
            self.ranking_area(),
        )?;
        let area_changed = self.layout_ranking_area((area_width > 0).then_some(RECT {
            left: view.right,
            right: baseline.right,
            ..view
        }))?;
        if recreate {
            if self.owns_window() {
                // SAFETY: a reparented child still carrying our state must be destroyed before reuse.
                unsafe { DestroyWindow(self.window) }
                    .map_err(|e| failure("destroy reparented taskbar child", e))?;
            }
            let text = wide(&self.state.content.borrow().text());
            self.window = create_child(self.parent, view, &self.state, &text)?;
            // SAFETY: this newly owned child needs the same opaque redirected surface as attach.
            unsafe { SetLayeredWindowAttributes(self.window, COLORREF(0), 255, LWA_ALPHA) }
                .map_err(|e| failure("set recovered taskbar opacity", e))?;
        }
        if parent_rect == self.parent_rect
            && !area_changed
            && current_buttons == reserved
            && rect(self.window)? == view
            && dpi == self.dpi
            // SAFETY: the owned child identity and host generation were checked above.
            && unsafe { IsWindowVisible(self.window).as_bool() }
        {
            return Ok(ReconcileOutcome::Unchanged);
        }
        // Recheck competing native children on environment changes, before reserving any space.
        if let Some(font) = font {
            self.state.font = font;
        }
        self.original_buttons = baseline;
        self.parent_rect = parent_rect;
        self.reserved_buttons = reserved;
        self.dpi = dpi;
        if current_buttons != reserved {
            set_rect(self.buttons, self.parent, reserved)?;
        }
        set_rect(self.window, self.parent, view)?;
        // SAFETY: our live owned view is shown without activating Explorer and then repainted.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(self.window), None, false);
        }
        if rect(self.buttons)? != reserved || self.status()?.view != view {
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
        self.cleanup()
    }

    fn cleanup(&mut self) -> Result<DetachOutcome, String> {
        let _dpi_context = DpiContext::enter(self.dpi_context)?;
        // A live child carrying this owner's unique state and the original ancestry is the
        // generation witness. HWND/PID equality alone cannot distinguish recycled shell handles.
        // SAFETY: only window metadata is read before deciding whether any host can be modified.
        let owns_generation =
            self.owns_window() && unsafe { GetParent(self.window).ok() } == Some(self.parent);
        // SAFETY: identity/ancestry reads do not dereference any foreign pointer.
        let same_host = unsafe {
            GetParent(self.parent).ok() == Some(self.root)
                && GetParent(self.buttons).ok() == Some(self.parent)
        };
        let restoration = if self.reservation_active
            && owns_generation
            && same_host
            && pid(self.root) == self.host_pid
            && pid(self.parent) == self.host_pid
            && pid(self.buttons) == self.host_pid
            && rect(self.parent).ok() == Some(self.parent_rect)
            && rect(self.buttons).ok() == Some(self.reserved_buttons)
        {
            // Keep the owned child alive as the generation witness until after the host write.
            set_rect(self.buttons, self.parent, self.original_buttons)
                .map(|()| DetachOutcome::Restored)
        } else {
            Ok(DetachOutcome::LayoutChanged)
        };
        self.reservation_active = false;
        self.ranking_area = None;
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
        let _ = self.cleanup();
    }
}

fn failure(operation: &str, error: impl std::fmt::Display) -> String {
    format!("{operation}: {error}")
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
            WS_EX_NOACTIVATE | WS_EX_LAYERED,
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
}
fn ensure_exclusive(
    parent: HWND,
    buttons: HWND,
    own: Option<HWND>,
    area: Option<HWND>,
) -> Result<(), String> {
    // SAFETY: only direct-child metadata is inspected; no foreign pointers are dereferenced.
    unsafe {
        let mut child = GetWindow(parent, GW_CHILD).ok();
        while let Some(window) = child {
            if window != buttons
                && Some(window) != own
                && Some(window) != area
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
fn create_font(dpi: u32) -> Result<Font, String> {
    let height = i32::try_from(dpi / 8).map_err(|e| failure("font DPI", e))?;
    // SAFETY: GDI returns an independently owned font; it is never selected across this call.
    let font = Font(unsafe {
        CreateFontW(
            -height.max(1),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    });
    if font.0.is_invalid() {
        return Err(failure(
            "create taskbar font",
            windows::core::Error::from_thread(),
        ));
    }
    Ok(font)
}
fn measure(
    parent: HWND,
    font: HFONT,
    dpi: u32,
    content: &DisplayContent,
) -> Result<[i32; DISPLAY_COLUMNS], String> {
    // SAFETY: DC belongs to the live parent; selection is restored before releasing it.
    unsafe {
        let dc = GetDC(Some(parent));
        if dc.is_invalid() {
            return Err("get taskbar measurement DC failed".into());
        }
        let previous = SelectObject(dc, font.into());
        let mut columns = [0; DISPLAY_COLUMNS];
        let mut success = true;
        for (index, (text, hint)) in content
            .lines()
            .iter()
            .zip(content.width_hints())
            .enumerate()
        {
            // Process names never control reserved width. The numeric field is measured
            // independently so even a rate wider than its usual hint remains complete.
            let numeric = content
                .process_parts(index)
                .map(|(_, rate)| format!("{rate}    "));
            let texts = if let Some(numeric) = numeric.as_ref() {
                [hint, numeric]
            } else {
                [text, hint]
            };
            for text in texts {
                let mut size = SIZE::default();
                success &= GetTextExtentPoint32W(
                    dc,
                    &text.encode_utf16().collect::<Vec<_>>(),
                    &raw mut size,
                )
                .as_bool();
                columns[index / 2] = columns[index / 2].max(size.cx);
            }
        }
        SelectObject(dc, previous);
        ReleaseDC(Some(parent), dc);
        if !success {
            return Err("measure taskbar content failed".into());
        }
        let padding = i32::try_from(dpi / 6).map_err(|e| failure("text padding", e))?;
        for column in &mut columns {
            if *column > 0 {
                *column += padding;
            }
        }
        Ok(columns)
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep child mouse dispatch and GDI paint lifetime together"
)]
unsafe extern "system" fn view_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows supplies CREATESTRUCTW with the stable boxed state passed at creation.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: this pointer is only populated while its Box owner remains alive.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ViewState;
    if !pointer.is_null() {
        // SAFETY: immutable state contains only the controller handle and owned font.
        let state = unsafe { &*pointer };
        match message {
            WM_LBUTTONUP => {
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
                    let content = state.content.borrow();
                    let widths = state.column_widths.get();
                    let mut left = 0;
                    for (column, width) in widths.into_iter().enumerate() {
                        if x >= left && x < left + width {
                            let rows = if content.lines().len() > 1 { 2 } else { 1 };
                            let row = usize::from(rows == 2 && y >= client.bottom / 2);
                            let direction = match content.item(column * 2 + row) {
                                Some(MonitorItem::ProcessUpload) => Some(0),
                                Some(MonitorItem::ProcessDownload) => Some(1),
                                _ => None,
                            };
                            if let Some(direction) = direction {
                                // SAFETY: asynchronous scalar action carries no borrowed data.
                                let _ = unsafe {
                                    PostMessageW(
                                        Some(state.controller),
                                        TASKBAR_PROCESS_MESSAGE,
                                        WPARAM(direction),
                                        LPARAM(0),
                                    )
                                };
                            }
                            break;
                        }
                        left += width;
                    }
                }
                return LRESULT(0);
            }
            WM_CONTEXTMENU | WM_LBUTTONDBLCLK => {
                let action = if message == WM_CONTEXTMENU {
                    TASKBAR_MENU_MESSAGE
                } else {
                    TASKBAR_OPEN_MESSAGE
                };
                // SAFETY: posting an action carries no borrowed pointer and lets the controller own
                // its modal menu and exit lifetime. The child never starts a nested menu loop.
                let _ = unsafe { PostMessageW(Some(state.controller), action, WPARAM(0), lp) };
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: paint buffers and UTF-16 text are local, font selection is restored, and
                // BeginPaint/EndPaint are paired. There are no retained borrows across a modal loop.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &raw mut paint);
                    let mut client = RECT::default();
                    let _ = GetClientRect(hwnd, &raw mut client);
                    // Keep a matched, readable pair even when the taskbar's theme overrides system
                    // text colors independently of the stock system-color brushes.
                    FillRect(dc, &raw const client, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, COLORREF(0));
                    let previous = SelectObject(dc, state.font.0.into());
                    let content = state.content.borrow();
                    let columns = state.column_widths.get();
                    let rows = if content.lines().len() > 1 { 2 } else { 1 };
                    for (index, text) in content.lines().iter().enumerate() {
                        let column = index / 2;
                        let row = i32::try_from(index % 2).expect("two rows");
                        let height = (client.bottom - client.top) / rows;
                        let left = client.left + columns[..column].iter().sum::<i32>();
                        let mut bounds = RECT {
                            left,
                            right: left + columns[column],
                            top: client.top + row * height,
                            bottom: client.top + (row + 1) * height,
                        };
                        if let Some((name, rate)) = content.process_parts(index) {
                            let mut size = SIZE::default();
                            let _ = GetTextExtentPoint32W(
                                dc,
                                &rate.encode_utf16().collect::<Vec<_>>(),
                                &raw mut size,
                            );
                            let padding = (client.bottom.max(1) / 8).max(4);
                            bounds.left += padding;
                            bounds.right -= padding;
                            let mut name_bounds = bounds;
                            name_bounds.right = (bounds.right - size.cx - padding).max(bounds.left);
                            DrawTextW(
                                dc,
                                &mut name.encode_utf16().collect::<Vec<_>>(),
                                &raw mut name_bounds,
                                DT_LEFT | DT_END_ELLIPSIS | DT_VCENTER | DT_SINGLELINE,
                            );
                            DrawTextW(
                                dc,
                                &mut rate.encode_utf16().collect::<Vec<_>>(),
                                &raw mut bounds,
                                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                            );
                        } else {
                            DrawTextW(
                                dc,
                                &mut text.encode_utf16().collect::<Vec<_>>(),
                                &raw mut bounds,
                                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                            );
                        }
                    }
                    SelectObject(dc, previous);
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: clear ownership identity before the HWND can be recycled.
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: forwards OS-supplied message arguments unchanged; child destruction never posts quit.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
