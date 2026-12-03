//! Small HWND policy adapter; no COM objects or window handles cross thread ownership.
#![allow(
    unsafe_code,
    reason = "WinUI HWND close-to-tray policy on its owning thread"
)]
use super::{Action, Controller};
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            PostMessageW, SW_HIDE, SW_RESTORE, SendMessageW, ShowWindow, WM_APP, WM_CLOSE,
            WM_NCDESTROY,
        },
    },
};

const CLOSE_POLICY: usize = 1;
const ALLOW_NATIVE_CLOSE: u32 = WM_APP + 76;

struct ClosePolicy {
    controller: Controller,
    allow_close: Cell<bool>,
}

#[cfg(test)]
pub(super) fn test_desktop() -> isize {
    use windows::Win32::System::{
        StationsAndDesktops::GetThreadDesktop, Threading::GetCurrentThreadId,
    };
    // SAFETY: borrows the test controller's desktop; the fixture retains it until the UI joins.
    unsafe {
        GetThreadDesktop(GetCurrentThreadId())
            .expect("test desktop")
            .0 as isize
    }
}

#[cfg(test)]
pub(super) fn test_attach(desktop: isize) {
    use windows::Win32::System::StationsAndDesktops::{HDESK, SetThreadDesktop};
    // SAFETY: this fresh thread has no windows or hooks and borrows the fixture's live desktop.
    unsafe {
        SetThreadDesktop(HDESK(desktop as *mut _)).expect("attach test desktop");
    }
}

pub(super) fn wake(window: isize) -> bool {
    // SAFETY: the opaque token identifies the controller for the duration of the joined UI thread.
    unsafe {
        PostMessageW(
            Some(HWND(window as *mut _)),
            super::super::MODERN_MESSAGE,
            WPARAM(0),
            LPARAM(0),
        )
        .is_ok()
    }
}

pub(super) fn install_close_policy(
    window: *mut core::ffi::c_void,
    visible: bool,
    controller: Controller,
) {
    set_icon(window, &controller);
    // SAFETY: Reactor supplies its live HWND and executes this work on the HWND's owning thread.
    unsafe {
        let state = Box::into_raw(Box::new(ClosePolicy {
            controller,
            allow_close: Cell::new(false),
        }));
        if !SetWindowSubclass(
            HWND(window),
            Some(close_policy),
            CLOSE_POLICY,
            state as usize,
        )
        .as_bool()
        {
            drop(Box::from_raw(state));
            panic!("cannot install WinUI close policy");
        }
        if !visible {
            let _ = ShowWindow(HWND(window), SW_HIDE);
        }
    }
}

pub(super) fn set_icon(window: *mut core::ffi::c_void, controller: &Controller) {
    // SAFETY: these callbacks run on the Reactor window's owning STA thread with its live HWND.
    if let Err(error) = unsafe { traffic_monitor_rs::application_icon::install(HWND(window)) } {
        controller.send(Action::Failed(format!(
            "set application window icon: {error}"
        )));
    }
}

pub(super) fn show(window: *mut core::ffi::c_void) {
    // SAFETY: executed by Reactor on the live window's owning STA thread.
    unsafe {
        let _ = ShowWindow(HWND(window), SW_RESTORE);
    }
}

pub(super) fn hide(window: *mut core::ffi::c_void) {
    // SAFETY: work runs on the owning UI thread while the Reactor window is live.
    unsafe {
        let _ = ShowWindow(HWND(window), SW_HIDE);
    }
}

pub(super) fn allow_close(window: *mut core::ffi::c_void) {
    // SAFETY: synchronously updates our own subclass on the same owning thread, with value-only
    // parameters. The policy data remains owned by the HWND until NCDESTROY.
    unsafe {
        SendMessageW(
            HWND(window),
            ALLOW_NATIVE_CLOSE,
            Some(WPARAM(0)),
            Some(LPARAM(0)),
        );
    }
}

unsafe extern "system" fn close_policy(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: common controls invokes this on the owning thread. The Box is installed once,
    // remains live for this HWND, and is reclaimed exactly once at NCDESTROY.
    unsafe {
        let state = &*(data as *const ClosePolicy);
        if message == ALLOW_NATIVE_CLOSE {
            state.allow_close.set(true);
            return LRESULT(0);
        }
        if message == WM_CLOSE && !state.allow_close.get() {
            state.controller.send(Action::Close);
            return LRESULT(0);
        }
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, Some(close_policy), CLOSE_POLICY);
            drop(Box::from_raw(data as *mut ClosePolicy));
        }
        DefSubclassProc(window, message, wp, lp)
    }
}

pub(super) fn dpi(window: *mut core::ffi::c_void) -> u32 {
    // SAFETY: Reactor supplies its live window on the owning thread.
    unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(HWND(window)) }
}
