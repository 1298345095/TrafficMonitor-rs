//! Observes Shell geometry without injecting code or borrowing the desktop owner in a callback.
use super::{
    DpiContext, GWLP_USERDATA, GetParent, GetWindowDpiAwarenessContext, GetWindowLongPtrW, HWND,
    LPARAM, PostMessageW, RECT, TaskbarDisplay, WPARAM, failure, rect, w,
};
use std::cell::Cell;
use windows::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            EVENT_OBJECT_LOCATIONCHANGE, FindWindowExW, GetWindowThreadProcessId, OBJID_WINDOW,
            SW_HIDE, SendMessageW, ShowWindow, WINEVENT_OUTOFCONTEXT, WM_APP,
        },
    },
};

pub(super) const HOST_LAYOUT_EVENT: u32 = WM_APP + 6;

#[derive(Clone, Copy)]
struct Geometry {
    root: HWND,
    parent: HWND,
    buttons: HWND,
    parent_bounds: RECT,
    button_bounds: RECT,
    area: Option<(HWND, isize)>,
}

#[derive(Default)]
pub(super) struct LayoutWatch {
    hook: Cell<HWINEVENTHOOK>,
    geometry: Cell<Option<Geometry>>,
    pending: Cell<bool>,
}

impl LayoutWatch {
    fn install(&self, process: u32) -> Result<(), String> {
        if !self.hook.get().is_invalid() {
            return Ok(());
        }
        // SAFETY: callback code remains loaded; OUTOFCONTEXT delivers on this owning UI thread.
        // Scope to the selected Shell process, including same-process private-desktop fixtures.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(location_changed),
                process,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            return Err(failure(
                "observe taskbar layout",
                windows::core::Error::from_thread(),
            ));
        }
        self.hook.set(hook);
        Ok(())
    }

    pub(super) fn begin_reconcile(&self) {
        self.pending.set(false);
    }

    pub(super) fn changed(&self, window: HWND, controller: HWND, hook: usize, source: HWND) {
        let Some(geometry) = self.geometry.get() else {
            return;
        };
        if hook != self.hook.get().0 as usize
            || ![geometry.root, geometry.parent, geometry.buttons].contains(&source)
        {
            return;
        }
        // SAFETY: only metadata is read; match the context used to capture these screen rectangles.
        let Ok(_context) =
            DpiContext::enter(unsafe { GetWindowDpiAwarenessContext(geometry.parent) })
        else {
            return;
        };
        if rect(geometry.parent).ok() == Some(geometry.parent_bounds)
            && rect(geometry.buttons).ok() == Some(geometry.button_bounds)
        {
            return;
        }
        if self.pending.replace(true) {
            return;
        }
        // SAFETY: window is our current state-bearing child. The ranking HWND is checked against
        // its saved state identity and UI thread before hiding, since HWNDs can be recycled.
        unsafe {
            let _ = ShowWindow(window, SW_HIDE);
            if let Some((area, identity)) = geometry.area {
                if GetWindowThreadProcessId(area, None) == GetCurrentThreadId()
                    && GetWindowLongPtrW(area, GWLP_USERDATA) == identity
                {
                    let _ = ShowWindow(area, SW_HIDE);
                }
            }
            // Only scalar identity is posted. Never reconcile here: native layout may still hold
            // the desktop's mutable taskbar borrow when WinEvent callbacks are dispatched.
            if PostMessageW(
                Some(controller),
                super::TASKBAR_LAYOUT_MESSAGE,
                WPARAM(window.0 as usize),
                LPARAM(0),
            )
            .is_err()
            {
                self.pending.set(false);
            }
        }
    }
}

impl Drop for LayoutWatch {
    fn drop(&mut self) {
        let hook = self.hook.get();
        if !hook.is_invalid() {
            // SAFETY: ViewState and its hook are created/dropped on the same owning UI thread.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

impl TaskbarDisplay {
    pub(super) fn watch_layout(&self) -> Result<(), String> {
        self.state.layout_watch.install(self.host_pid)?;
        // Use the committed lease, not a fresh baseline: Shell may have moved again between
        // verification and arming. Such a change must invalidate the just-submitted layout too.
        let (buttons, parent_bounds, button_bounds) = match self.reservation {
            super::Reservation::Classic(lease) => {
                (lease.buttons, lease.parent_rect, lease.reserved_buttons)
            }
            super::Reservation::Native(lease) => {
                let parent = super::translated(lease.original, lease.original, rect(self.parent)?);
                (
                    lease.bridge,
                    parent,
                    super::translated(lease.applied, lease.original, parent),
                )
            }
        };
        self.state.layout_watch.geometry.set(Some(Geometry {
            root: self.root,
            parent: self.parent,
            buttons,
            parent_bounds,
            button_bounds,
            // SAFETY: ranking_area() validates the owned state-bearing child before returning it.
            area: self
                .ranking_area()
                .map(|area| (area, unsafe { GetWindowLongPtrW(area, GWLP_USERDATA) })),
        }));
        self.state.layout_watch.pending.set(false);
        self.state.layout_watch.changed(
            self.window,
            self.state.controller,
            self.state.layout_watch.hook.get().0 as usize,
            self.parent,
        );
        Ok(())
    }
}

unsafe extern "system" fn location_changed(
    hook: HWINEVENTHOOK,
    _event: u32,
    source: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if source.0.is_null() || object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    // SAFETY: read handles only. The observed root/parent/button shapes cover both supported
    // Shell hierarchies. Never dereference foreign userdata or inject a subclass into Explorer.
    unsafe {
        let candidates = [
            Some(source),
            GetParent(source).ok(),
            FindWindowExW(Some(source), None, w!("ReBarWindow32"), None).ok(),
            FindWindowExW(Some(source), None, w!("WorkerW"), None).ok(),
        ];
        for parent in candidates.into_iter().flatten() {
            if let Ok(view) = FindWindowExW(Some(parent), None, super::CLASS, None) {
                if GetWindowThreadProcessId(view, None) == GetCurrentThreadId() {
                    // The class and thread identify our own WndProc; it checks hook/source identity
                    // against its current geometry. No desktop or TaskbarDisplay borrow escapes.
                    SendMessageW(
                        view,
                        HOST_LAYOUT_EVENT,
                        Some(WPARAM(hook.0 as usize)),
                        Some(LPARAM(source.0 as isize)),
                    );
                }
            }
        }
    }
}
