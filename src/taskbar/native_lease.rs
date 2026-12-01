//! Narrow lease for the observed native bridge shape. This is not a public Shell contract.
use super::{
    DestroyWindow, DetachOutcome, DisplayContent, DpiContext, FindWindowExW, GW_CHILD, GW_HWNDNEXT,
    GetClientRect, GetDpiForWindow, GetParent, GetWindow, GetWindowDpiAwarenessContext, HWND,
    InvalidateRect, IsWindowVisible, PCWSTR, POINT, RECT, ReconcileOutcome, Reservation,
    SW_SHOWNOACTIVATE, SetLayeredWindowAttributes, ShowWindow, TaskbarDisplay, TaskbarFont,
    create_child, create_font, failure, measure, opacity, pid, rect, register_view_class, set_rect,
    view_state, w, wide,
};
use windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT;
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    Graphics::Gdi::ClientToScreen,
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::GetClassNameW,
};

const BRIDGE: PCWSTR = w!("Windows.UI.Composition.DesktopWindowContentBridge");

#[derive(Clone, Copy)]
pub(super) struct NativeLease {
    pub root: HWND,
    pub bridge: HWND,
    pub pid: u32,
    birth: u64,
    primary: bool,
    pub original: RECT,
    pub applied: RECT,
    pub dpi: u32,
    pub context: DPI_AWARENESS_CONTEXT,
    axis: super::Axis,
    active: bool,
}

impl NativeLease {
    pub fn discover(root: HWND) -> Result<Option<Self>, String> {
        // SAFETY: only direct known-class children and visibility metadata are queried.
        unsafe {
            let classic = FindWindowExW(Some(root), None, w!("ReBarWindow32"), None)
                .or_else(|_| FindWindowExW(Some(root), None, w!("WorkerW"), None))
                .ok()
                .and_then(|parent| {
                    FindWindowExW(Some(parent), None, w!("MSTaskSwWClass"), None)
                        .or_else(|_| {
                            FindWindowExW(Some(parent), None, w!("MSTaskListWClass"), None)
                        })
                        .ok()
                });
            let surface = classic.and_then(|buttons| {
                if class_name(buttons) == "MSTaskListWClass" {
                    Some(buttons)
                } else {
                    FindWindowExW(Some(buttons), None, w!("MSTaskListWClass"), None).ok()
                }
            });
            if surface.is_some_and(|surface| IsWindowVisible(surface).as_bool()) {
                return Ok(None);
            }
            let mut bridge = None;
            let mut next = FindWindowExW(Some(root), None, BRIDGE, None).ok();
            while let Some(window) = next {
                if IsWindowVisible(window).as_bool() && bridge.replace(window).is_some() {
                    return Err("native taskbar has multiple visible content bridges".into());
                }
                next = FindWindowExW(Some(root), Some(window), BRIDGE, None).ok();
            }
            let Some(bridge) = bridge else {
                return if classic
                    .is_some_and(|buttons| surface.is_none() && IsWindowVisible(buttons).as_bool())
                {
                    // Preserve the established wrapper-only classic path when no native bridge exists.
                    Ok(None)
                } else if classic.is_some() {
                    Err("classic task-list surface is hidden and no native content bridge is visible".into())
                } else {
                    Ok(None)
                };
            };
            if classic.is_some() && surface.is_none() {
                return Err("native/classic taskbar layout is ambiguous: legacy container has no task-list surface".into());
            }
            let context = GetWindowDpiAwarenessContext(root);
            let _context = DpiContext::enter(context)?;
            let original = client_bounds(root)?;
            let axis = super::Axis::from_bounds(original)?;
            if !super::targets::root_is_current(root)
                || rect(root)? != original
                || rect(bridge)? != original
            {
                return Err(
                    "native taskbar requires an unreserved full-root bridge with a clear axis"
                        .into(),
                );
            }
            let host_pid = pid(root);
            let lease = Self {
                root,
                bridge,
                pid: host_pid,
                birth: birth(host_pid)?,
                primary: super::targets::is_primary(root),
                original,
                applied: original,
                dpi: GetDpiForWindow(root),
                context,
                axis,
                active: false,
            };
            if !lease.same_host() {
                return Err("native taskbar bridge identity changed".into());
            }
            lease.exclusive(None, None, None)?;
            Ok(Some(lease))
        }
    }

    pub fn same_host(&self) -> bool {
        // SAFETY: borrowed handles are validated by metadata and the process birth reading.
        unsafe {
            super::targets::root_is_current(self.root)
                && super::targets::is_primary(self.root) == self.primary
                && GetParent(self.bridge).ok() == Some(self.root)
                && class_name(self.bridge) == "Windows.UI.Composition.DesktopWindowContentBridge"
                && pid(self.root) == self.pid
                && pid(self.bridge) == self.pid
                && birth(self.pid).ok() == Some(self.birth)
        }
    }

    pub fn geometry_owned(&self) -> bool {
        // Saved rectangles use the attachment origin as a coordinate frame. Compare their
        // parent-local shape at today's origin, so auto-hide translation is not host takeover.
        self.same_host()
            && self
                .applied_bounds()
                .is_ok_and(|applied| rect(self.bridge).ok() == Some(applied))
    }

    fn current_original(&self) -> Result<RECT, String> {
        let current = client_bounds(self.root)?;
        if !super::same_size(current, self.original) || rect(self.root)? != current {
            return Err("native taskbar client size changed".into());
        }
        Ok(current)
    }

    fn applied_bounds(&self) -> Result<RECT, String> {
        Ok(super::translated(
            self.applied,
            self.original,
            self.current_original()?,
        ))
    }

    pub fn exclusive(
        &self,
        own: Option<HWND>,
        area: Option<HWND>,
        input: Option<HWND>,
    ) -> Result<(), String> {
        // SAFETY: inspect direct-child metadata only, allowing the observed shell skeleton.
        unsafe {
            let mut next = GetWindow(self.root, GW_CHILD).ok();
            while let Some(window) = next {
                if Some(window) != own
                    && Some(window) != area
                    && Some(window) != input
                    && window != self.bridge
                    && IsWindowVisible(window).as_bool()
                    && (pid(window) != self.pid
                        || !(matches!(
                            class_name(window).as_str(),
                            "ReBarWindow32" | "WorkerW" | "Start" | "TrayNotifyWnd"
                        ) || (class_name(window) == "TrayDummySearchControl" && {
                            // Observed same-host native placeholder has neither width nor height.
                            // A nonempty instance remains a competing child.
                            let bounds = rect(window)?;
                            bounds.left == bounds.right && bounds.top == bounds.bottom
                        })))
                {
                    return Err(format!(
                        "native taskbar occupied by an unknown visible child: hwnd={window:?}, class={}, pid={}, rect={:?}",
                        class_name(window),
                        pid(window),
                        rect(window)?
                    ));
                }
                next = GetWindow(window, GW_HWNDNEXT).ok();
            }
        }
        Ok(())
    }

    pub fn bounds(&self, visible: i32, ranking: i32) -> Result<(RECT, Option<RECT>, RECT), String> {
        let original = self.current_original()?;
        let extent = visible
            .checked_add(ranking)
            .filter(|width| *width > 0)
            .ok_or("native taskbar monitor extent is invalid")?;
        if visible <= 0 || ranking < 0 || self.axis.major(original) <= extent {
            return Err("native taskbar has insufficient space for the monitor".into());
        }
        let start = self.axis.end(original) - self.axis.major(original);
        let view = self.axis.with_end(original, start + visible);
        let reserved = self.axis.with_start(original, start + extent);
        let area = (ranking > 0).then(|| {
            self.axis.with_start(
                self.axis.with_end(original, start + extent),
                start + visible,
            )
        });
        Ok((view, area, reserved))
    }

    pub fn apply(&mut self, value: RECT) -> Result<(), String> {
        if !self.geometry_owned() {
            return Err("native taskbar bridge lease was replaced".into());
        }
        // Record the intended write first, so a post-write error can perform guarded rollback.
        let previous = self.applied;
        let was_active = self.active;
        let current = self.current_original()?;
        self.applied = super::translated(value, current, self.original);
        self.active = true;
        if let Err(error) = set_rect(self.bridge, self.root, value) {
            if rect(self.bridge).ok() == Some(super::translated(previous, self.original, current)) {
                self.applied = previous;
                self.active = was_active;
            }
            return Err(error);
        }
        if !self.geometry_owned() {
            return Err("native taskbar bridge reservation verification failed".into());
        }
        Ok(())
    }

    pub fn restore(&mut self, witness: bool) -> Result<DetachOutcome, String> {
        let result = if self.active && witness && self.geometry_owned() {
            let current = self.current_original()?;
            set_rect(self.bridge, self.root, current)?;
            if !self.same_host()
                || client_bounds(self.root)? != current
                || rect(self.bridge)? != current
            {
                return Err("native taskbar bridge restoration verification failed".into());
            }
            DetachOutcome::Restored
        } else {
            DetachOutcome::LayoutChanged
        };
        self.active = false;
        Ok(result)
    }
}

impl TaskbarDisplay {
    #[allow(
        clippy::too_many_lines,
        reason = "allocate the owned witness before the foreign lease write"
    )]
    pub(super) fn attach_native(
        controller: HWND,
        content: DisplayContent,
        lease: NativeLease,
    ) -> Result<Self, String> {
        let _context = DpiContext::enter(lease.context)?;
        let font_spec = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        let font = create_font(lease.dpi, &font_spec)?;
        let columns = measure(
            lease.root,
            font.0,
            lease.dpi,
            &content,
            lease.axis,
            lease.axis.cross(lease.original),
        )?;
        let ranking =
            i32::from(content.ranking_area_width()) * i32::try_from(lease.dpi).unwrap_or(96) / 96;
        let (view, area, reserved) = lease.bounds(columns.extent, ranking)?;
        register_view_class()?;
        let text = wide(&content.text());
        let state = view_state(controller, font, font_spec, content, columns);
        let window = create_child(lease.root, view, &state, &text)?;
        let mut display = Self {
            window,
            ranking_area: None,
            state,
            root: lease.root,
            parent: lease.root,
            host_pid: lease.pid,
            reservation: Reservation::Native(lease),
            dpi_context: lease.context,
            dpi: lease.dpi,
            target_device: super::targets::monitor_identity(lease.root),
        };
        display.layout_ranking_area(area)?;
        let (key, flags) = opacity(&display.state.content.borrow());
        // SAFETY: only the owned hidden view is changed, with no content borrow held across call.
        unsafe { SetLayeredWindowAttributes(window, key, 255, flags) }
            .map_err(|e| failure("set native taskbar opacity", e))?;
        lease.exclusive(Some(window), display.ranking_area(), display.input_window())?;
        if let Reservation::Native(lease) = &mut display.reservation {
            lease.apply(reserved)?;
        }
        display.verify_native(view, area)?;
        display.show_owned(true);
        display.sync_input()?;
        Ok(display)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep native lease validation, hidden relayout and verification together"
    )]
    pub(super) fn reconcile_native(&mut self) -> Result<ReconcileOutcome, String> {
        let Reservation::Native(lease) = self.reservation else {
            unreachable!()
        };
        let _context = DpiContext::enter(lease.context)?;
        // SAFETY: reads the selected root's DPI; a new font/layout is built in its current context.
        if !lease.geometry_owned() || unsafe { GetDpiForWindow(self.root) } != lease.dpi {
            self.show_owned(false);
            return self.rebuild_on(self.root);
        }
        if let Err(error) = lease.exclusive(
            self.owns_window().then_some(self.window),
            self.ranking_area(),
            self.input_window(),
        ) {
            self.show_owned(false);
            return Err(error);
        }
        // Clone all content needed for layout before synchronous native calls can dispatch paint.
        let content = self.state.content.borrow().clone();
        let font_spec = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        let font = (font_spec != self.state.font_spec)
            .then(|| create_font(lease.dpi, &font_spec))
            .transpose()?;
        let columns = match measure(
            self.parent,
            font.as_ref().unwrap_or(&self.state.font).0,
            lease.dpi,
            &content,
            lease.axis,
            lease.axis.cross(lease.original),
        ) {
            Ok(columns) => columns,
            Err(error) => {
                self.show_owned(false);
                return Err(error);
            }
        };
        let ranking =
            i32::from(content.ranking_area_width()) * i32::try_from(lease.dpi).unwrap_or(96) / 96;
        let (view, area, reserved) = match lease.bounds(columns.extent, ranking) {
            Ok(bounds) => bounds,
            Err(error) => {
                self.show_owned(false);
                return Err(error);
            }
        };
        // SAFETY: metadata only; the state pointer is checked separately from parentage.
        let recreate =
            !self.owns_window() || unsafe { GetParent(self.window).ok() } != Some(self.parent);
        let area_matches = match (area, self.ranking_area()) {
            (None, None) => true,
            (Some(bounds), Some(window)) => {
                rect(window)? == bounds
                // SAFETY: owned ranking handle was checked by its state pointer.
                && unsafe { GetParent(window).ok() } == Some(self.root)
                && unsafe { IsWindowVisible(window).as_bool() }
            }
            _ => false,
        };
        self.state.layout.set(columns);
        if !recreate
            && area_matches
            && font.is_none()
            && lease.applied_bounds()? == reserved
            && rect(self.window)? == view
            && unsafe { IsWindowVisible(self.window).as_bool() }
        {
            return Ok(if self.sync_input()? {
                ReconcileOutcome::LayoutChanged
            } else {
                ReconcileOutcome::Unchanged
            });
        }
        self.show_owned(false);
        if let Some(font) = font {
            self.state.font = font;
            self.state.font_spec = font_spec;
        }
        if recreate {
            if self.owns_window() {
                // SAFETY: this state-bearing child is ours even after external reparenting.
                unsafe { DestroyWindow(self.window) }
                    .map_err(|e| failure("destroy reparented native view", e))?;
            }
            self.window = create_child(self.parent, view, &self.state, &wide(&content.text()))?;
            let (key, flags) = opacity(&content);
            // SAFETY: newly created owned view, no RefCell borrow across synchronous calls.
            unsafe { SetLayeredWindowAttributes(self.window, key, 255, flags) }
                .map_err(|e| failure("recovered native taskbar opacity", e))?;
        }
        self.layout_ranking_area(area)?;
        if reserved != lease.applied_bounds()? {
            if let Reservation::Native(lease) = &mut self.reservation {
                lease.apply(reserved)?;
            }
        }
        set_rect(self.window, self.parent, view)?;
        self.verify_native(view, area)?;
        self.show_owned(true);
        self.sync_input()?;
        Ok(if recreate {
            ReconcileOutcome::Recovered
        } else {
            ReconcileOutcome::LayoutChanged
        })
    }

    fn verify_native(&self, view: RECT, area: Option<RECT>) -> Result<(), String> {
        let Reservation::Native(lease) = self.reservation else {
            unreachable!()
        };
        let status = self.status()?;
        let area_matches = match (area, self.ranking_area()) {
            (None, None) => true,
            (Some(bounds), Some(window)) => {
                rect(window)? == bounds && unsafe { GetParent(window).ok() } == Some(self.root)
            }
            _ => false,
        };
        if !status.is_child
            || status.parent != self.root
            || status.view != view
            || !area_matches
            || !lease.geometry_owned()
        {
            return Err("native taskbar owned view/bridge geometry verification failed".into());
        }
        Ok(())
    }

    pub(super) fn show_owned(&self, show: bool) {
        let command = if show {
            SW_SHOWNOACTIVATE
        } else {
            windows::Win32::UI::WindowsAndMessaging::SW_HIDE
        };
        // SAFETY: each HWND's unique state ownership is checked before visibility changes.
        unsafe {
            if self.owns_window() {
                let _ = ShowWindow(self.window, command);
                if show {
                    let _ = InvalidateRect(Some(self.window), None, false);
                }
            }
            if let Some(window) = self.ranking_area() {
                let _ = ShowWindow(window, command);
            }
            if !show {
                if let Some(window) = self.input_window() {
                    let _ = ShowWindow(window, command);
                }
            }
        }
    }

    pub(super) fn cleanup_native(&mut self, retry_release: bool) -> Result<DetachOutcome, String> {
        let Reservation::Native(mut lease) = self.reservation else {
            unreachable!()
        };
        let context = DpiContext::enter(lease.context);
        // SAFETY: metadata read after state-pointer ownership check; no borrowed foreign pointers.
        let witness =
            self.owns_window() && unsafe { GetParent(self.window).ok() } == Some(self.root);
        let restoration = match &context {
            Ok(_) if retry_release && lease.active && lease.geometry_owned() && !witness => {
                Err("old native taskbar reservation still exists without its owned witness".into())
            }
            Ok(_) => lease.restore(witness),
            Err(error) => Err(error.clone()),
        };
        self.reservation = Reservation::Native(lease);
        if retry_release && restoration.is_err() {
            // Retain the original live witness and active lease across a failed retarget retry.
            return restoration;
        }
        self.destroy_input()?;
        self.ranking_area = None;
        if self.owns_window() {
            // SAFETY: restore while witness is live, then destroy before freeing ViewState.
            unsafe { DestroyWindow(self.window) }
                .map_err(|e| failure("destroy native taskbar view", e))?;
        }
        restoration
    }
}

fn birth(process_id: u32) -> Result<u64, String> {
    // SAFETY: query-only handle belongs to this call; initialized output scalars are writable.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id)
            .map_err(|e| failure("native taskbar process identity", e))?;
        let mut created = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let result = GetProcessTimes(
            process,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        );
        let _ = CloseHandle(process);
        result.map_err(|e| failure("native taskbar process birth", e))?;
        Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }
}

fn class_name(window: HWND) -> String {
    let mut text = [0_u16; 256];
    // SAFETY: bounded writable class-name buffer; no titles or foreign pointers are read.
    let count = unsafe { GetClassNameW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)])
}

fn client_bounds(root: HWND) -> Result<RECT, String> {
    // SAFETY: read-only geometry with initialized writable SDK buffers.
    unsafe {
        let mut bounds = RECT::default();
        GetClientRect(root, &raw mut bounds).map_err(|e| failure("native root client", e))?;
        let mut origin = POINT {
            x: bounds.left,
            y: bounds.top,
        };
        ClientToScreen(root, &raw mut origin)
            .ok()
            .map_err(|e| failure("native root origin", e))?;
        Ok(RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + bounds.right,
            bottom: origin.y + bounds.bottom,
        })
    }
}
