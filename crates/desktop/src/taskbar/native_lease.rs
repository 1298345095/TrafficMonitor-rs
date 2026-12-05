//! Native taskbar metadata and a reversible XAML button-layout reservation.
use super::{
    DestroyWindow, DetachOutcome, DisplayContent, DpiContext, FindWindowExW, GW_CHILD, GW_HWNDNEXT,
    GetClientRect, GetDpiForWindow, GetParent, GetWindow, GetWindowDpiAwarenessContext, HWND,
    InvalidateRect, IsWindowVisible, POINT, RECT, ReconcileOutcome, Reservation, SW_SHOWNOACTIVATE,
    ShowWindow, TaskbarDisplay, TaskbarFont, create_child, create_font, failure, measure, pid,
    rect, register_view_class, set_rect, view_state, w, wide,
};
use crate::display_settings::NativeTaskbarPosition;
use windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT;
use windows::Win32::{
    Foundation::FILETIME,
    Graphics::Gdi::ClientToScreen,
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::GetClassNameW,
};
use windows_core::Owned;

const BRIDGE_CLASS: &str = "Windows.UI.Composition.DesktopWindowContentBridge";

fn trailing_bounds(
    original: RECT,
    visible: i32,
    ranking: i32,
    notification: i32,
) -> Result<(RECT, Option<RECT>, RECT), String> {
    let extent = visible
        .checked_add(ranking)
        .ok_or("native taskbar extent overflow")?;
    if notification <= 0 || notification >= original.right - original.left {
        return Err("native taskbar notification width is invalid".into());
    }
    let available = super::Axis::Horizontal.with_end(original, original.right - notification);
    let (view, area, _) = super::Axis::Horizontal.trailing(available, visible, ranking)?;
    // Shell already accounts for the notification area. Reserve only our own width;
    // including the tray width here would shrink the task buttons twice.
    let reserved = super::Axis::Horizontal.with_end(original, original.right - extent);
    Ok((view, area, reserved))
}

#[cfg(test)]
mod placement_tests {
    use super::*;

    #[test]
    fn trailing_monitor_follows_tray_width_without_reserving_the_tray_twice() {
        let original = RECT {
            left: -1600,
            top: -48,
            right: 0,
            bottom: 0,
        };
        for (visible, ranking) in [(134, 0), (302, 100), (450, 150)] {
            for notification in [100, 230] {
                let (view, area, reserved) =
                    trailing_bounds(original, visible, ranking, notification).unwrap();
                assert_eq!(view.right - view.left, visible);
                assert_eq!(view.top, original.top);
                assert_eq!(view.bottom, original.bottom);
                assert_eq!(view.right + ranking, original.right - notification);
                if ranking == 0 {
                    assert!(area.is_none());
                } else {
                    let area = area.unwrap();
                    assert_eq!(area.left, view.right);
                    assert_eq!(area.right - area.left, ranking);
                    assert_eq!(area.right, original.right - notification);
                }
                assert_eq!(reserved.left, original.left);
                assert_eq!(original.right - reserved.right, visible + ranking);
            }
        }
        assert!(trailing_bounds(original, 450, 150, 1200).is_err());
        assert!(trailing_bounds(original, 134, 0, 0).is_err());
    }
}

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
    position: NativeTaskbarPosition,
    connection: Option<traffic_monitor_taskbar_layout::client::Connection>,
}

impl NativeLease {
    pub fn discover(root: HWND) -> Result<Option<Self>, String> {
        // SAFETY: only direct known-class children and visibility metadata are queried.
        unsafe {
            let classic_container = FindWindowExW(Some(root), None, w!("ReBarWindow32"), None)
                .or_else(|_| FindWindowExW(Some(root), None, w!("WorkerW"), None))
                .ok();
            let classic = classic_container.and_then(|parent| {
                FindWindowExW(Some(parent), None, w!("MSTaskSwWClass"), None)
                    .or_else(|_| FindWindowExW(Some(parent), None, w!("MSTaskListWClass"), None))
                    .ok()
            });
            let surface = classic.and_then(|buttons| {
                if class_name(buttons) == "MSTaskListWClass" {
                    Some(buttons)
                } else {
                    FindWindowExW(Some(buttons), None, w!("MSTaskListWClass"), None).ok()
                }
            });
            let classic_visible = surface.is_some_and(|surface| IsWindowVisible(surface).as_bool());
            let mut bridge = None;
            // WS_VISIBLE also applies to compatibility windows covered by the XAML bridge.
            // Walk siblings front to back so only the foreground presentation owns the lease.
            let mut next = GetWindow(root, GW_CHILD).ok();
            while let Some(window) = next {
                if classic_visible && Some(window) == classic_container && bridge.is_none() {
                    return Ok(None);
                }
                if class_name(window) == BRIDGE_CLASS
                    && IsWindowVisible(window).as_bool()
                    && bridge.replace(window).is_some()
                {
                    return Err("native taskbar has multiple visible content bridges".into());
                }
                next = GetWindow(window, GW_HWNDNEXT).ok();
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
            if axis != super::Axis::Horizontal {
                return Err("native XAML taskbar requires a horizontal layout".into());
            }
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
                position: NativeTaskbarPosition::default(),
                connection: None,
            };
            if !lease.same_host() {
                return Err("native taskbar bridge identity changed".into());
            }
            lease.exclusive(None, None)?;
            Ok(Some(lease))
        }
    }

    pub fn same_host(&self) -> bool {
        // SAFETY: borrowed handles are validated by metadata and the process birth reading.
        unsafe {
            super::targets::root_is_current(self.root)
                && super::targets::is_primary(self.root) == self.primary
                && GetParent(self.bridge).ok() == Some(self.root)
                && class_name(self.bridge) == BRIDGE_CLASS
                && pid(self.root) == self.pid
                && pid(self.bridge) == self.pid
                && birth(self.pid).ok() == Some(self.birth)
        }
    }

    pub fn geometry_owned(&self) -> bool {
        // The content bridge includes the taskbar backdrop and must retain its full-root shape.
        self.same_host()
            && self
                .current_original()
                .is_ok_and(|applied| rect(self.bridge).ok() == Some(applied))
            && self.connection.map_or(!self.active, |connection| {
                !self.active || connection.is_current()
            })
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

    pub fn exclusive(&self, own: Option<HWND>, area: Option<HWND>) -> Result<(), String> {
        // SAFETY: inspect direct-child metadata only, allowing the observed shell skeleton.
        unsafe {
            let mut next = GetWindow(self.root, GW_CHILD).ok();
            while let Some(window) = next {
                if Some(window) != own
                    && Some(window) != area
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
        if self.position == NativeTaskbarPosition::BeforeNotificationArea {
            let notification = self
                .connection
                .ok_or("native taskbar connection is missing")?
                .notification_width()?;
            return trailing_bounds(original, visible, ranking, notification);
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

    fn connect(&mut self) -> Result<(), String> {
        if self.connection.is_none() {
            let executable =
                std::env::current_exe().map_err(|e| failure("desktop executable location", e))?;
            let library = executable
                .parent()
                .ok_or("desktop executable directory is missing")?
                .join("traffic_monitor_taskbar_layout.dll");
            self.connection = Some(traffic_monitor_taskbar_layout::client::Connection::connect(
                self.root, &library,
            )?);
        }
        Ok(())
    }

    pub fn apply(&mut self, value: RECT) -> Result<(), String> {
        if !self.geometry_owned() {
            return Err("native taskbar bridge lease was replaced".into());
        }
        let current = self.current_original()?;
        self.connect()?;
        // Keep the connection before writing so attachment failure can release its undo record.
        self.applied = super::translated(value, current, self.original);
        self.active = true;
        let connection = self.connection.ok_or("native XAML connection is missing")?;
        match self.position {
            NativeTaskbarPosition::Left => connection
                .reserve(f64::from(value.left - current.left) * 96.0 / f64::from(self.dpi))?,
            NativeTaskbarPosition::BeforeNotificationArea => connection.reserve_right(
                f64::from(current.right - value.right) * 96.0 / f64::from(self.dpi),
            )?,
        }
        if !self.geometry_owned() {
            return Err("native taskbar bridge reservation verification failed".into());
        }
        Ok(())
    }

    pub fn restore(&mut self, _witness: bool) -> Result<DetachOutcome, String> {
        // The adapter owns the exact XAML undo record even after the outer HWND shape changes.
        if let Some(connection) = self.connection {
            connection.release()?;
        }
        let result = if self.active && self.same_host() {
            DetachOutcome::Restored
        } else {
            DetachOutcome::LayoutChanged
        };
        self.active = false;
        self.connection = None;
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
        let font = create_font(&font_spec)?;
        let columns = measure(
            &font.0,
            lease.dpi,
            &content,
            lease.axis,
            lease.axis.cross(lease.original),
        )?;
        let ranking =
            i32::from(content.ranking_area_width()) * i32::try_from(lease.dpi).unwrap_or(96) / 96;
        let position = content.native_taskbar_position();
        // Allocate hidden windows before connecting, so every acquired claim has a Drop owner.
        let (view, _, _) = lease.bounds(columns.extent, ranking)?;
        register_view_class()?;
        let text = wide(&content.text());
        let state = view_state(controller, font, font_spec, content, columns);
        let window = create_child(lease.root, view, &state, &text, super::Backdrop::NativeXaml)?;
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
        if let Reservation::Native(lease) = &mut display.reservation {
            lease.position = position;
            if position == NativeTaskbarPosition::BeforeNotificationArea {
                lease.connect()?;
            }
        }
        let Reservation::Native(lease) = display.reservation else {
            unreachable!()
        };
        let (view, area, reserved) = lease.bounds(columns.extent, ranking)?;
        set_rect(display.window, display.parent, view)?;
        display.layout_ranking_area(area)?;
        display.state.present(window)?;
        lease.exclusive(Some(window), display.ranking_area())?;
        if let Reservation::Native(lease) = &mut display.reservation {
            lease.apply(reserved)?;
        }
        display.verify_native(view, area)?;
        display.show_owned(true);
        display.sync_input()?;
        display.watch_layout()?;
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
        ) {
            self.show_owned(false);
            return Err(error);
        }
        // Clone all content needed for layout before synchronous native calls can dispatch paint.
        let content = self.state.content.borrow().clone();
        if content.native_taskbar_position() != lease.position {
            self.show_owned(false);
            return self.rebuild_on(self.root);
        }
        let font_spec = content
            .taskbar_frame()
            .map_or_else(TaskbarFont::default, |frame| frame.appearance.font.clone());
        let font = (font_spec != self.state.font_spec)
            .then(|| create_font(&font_spec))
            .transpose()?;
        let columns = match measure(
            &font.as_ref().unwrap_or(&self.state.font).0,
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
            if !self.state.surface.borrow().is_valid() {
                self.state.present(self.window)?;
            }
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
            self.window = create_child(
                self.parent,
                view,
                &self.state,
                &wide(&content.text()),
                super::Backdrop::NativeXaml,
            )?;
        }
        self.layout_ranking_area(area)?;
        if reserved != lease.applied_bounds()?
            && let Reservation::Native(lease) = &mut self.reservation
        {
            lease.apply(reserved)?;
        }
        set_rect(self.window, self.parent, view)?;
        self.verify_native(view, area)?;
        self.state.present(self.window)?;
        self.show_owned(true);
        self.sync_input()?;
        self.watch_layout()?;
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
            Ok(_) => lease.restore(witness),
            Err(error) => Err(error.clone()),
        };
        self.reservation = Reservation::Native(lease);
        if retry_release && restoration.is_err() {
            // Retain the original live witness and active lease across a failed retarget retry.
            return restoration;
        }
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
        let process = Owned::new(
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id)
                .map_err(|e| failure("native taskbar process identity", e))?,
        );
        let mut created = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let result = GetProcessTimes(
            *process,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        );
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
