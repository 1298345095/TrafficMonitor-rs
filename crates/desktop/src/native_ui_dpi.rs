#![allow(
    unsafe_code,
    reason = "scoped Win32 DPI context and native dialog geometry"
)]

//! Converts the existing native dialogs' 96-DPI coordinates to physical pixels.
//! Skin, taskbar and independently laid-out process windows keep their own DPI policy.

use windows::{
    Win32::{
        Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RedrawWindow},
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
                GetDpiForWindow, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DestroyWindow, EnumChildWindows, GetParent,
                GetPropW, HMENU, MoveWindow, RemovePropW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
                SetPropW, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DPICHANGED, WM_NCDESTROY,
                WS_CHILD,
            },
        },
    },
    core::{BOOL, PCWSTR, Param, w},
};

/// A UI-thread DPI context restored automatically when its scope ends.
pub struct Context(DPI_AWARENESS_CONTEXT);

/// Enter this window's native coordinate context for UI construction or geometry queries.
/// # Errors
/// Returns a native context-query/switch failure.
pub fn enter(window: HWND) -> windows::core::Result<Context> {
    // SAFETY: the returned guard restores this same calling thread before its scope ends.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(window));
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Context(previous))
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: this guard restores the creating thread's context before returning to its caller.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}

fn scaled(value: i32, numerator: u32, denominator: u32) -> i32 {
    let value = i64::from(value) * i64::from(numerator);
    let half = i64::from(denominator) / 2 * value.signum();
    let rounded = (value + half) / i64::from(denominator);
    i32::try_from(rounded.clamp(i64::from(i32::MIN), i64::from(i32::MAX)))
        .expect("clamped native coordinate fits i32")
}

/// Convert a dialog's 96-DPI layout coordinate to physical pixels.
#[must_use]
pub fn pixels(window: HWND, value: i32) -> i32 {
    // SAFETY: querying DPI neither borrows nor changes the native window.
    scaled(value, unsafe { GetDpiForWindow(window) }.max(96), 96)
}

/// Convert native geometry back to the dialog's 96-DPI layout coordinates.
#[must_use]
pub fn logical(window: HWND, value: i32) -> i32 {
    // SAFETY: querying DPI neither borrows nor changes the native window.
    scaled(value, 96, unsafe { GetDpiForWindow(window) }.max(96))
}

/// Create a native dialog/control from its existing 96-DPI layout.
///
/// # Safety
/// The caller must satisfy `CreateWindowExW`'s class, owner, callback and parameter lifetimes.
/// All owned children must be created on the same UI thread.
/// # Errors
/// Returns native DPI-context, window creation or subclass installation failures.
#[allow(
    clippy::too_many_arguments,
    reason = "thin adapter preserves the Win32 creation contract"
)]
pub unsafe fn create_window<P1: Param<PCWSTR>, P2: Param<PCWSTR>>(
    ex_style: WINDOW_EX_STYLE,
    class: P1,
    title: P2,
    style: WINDOW_STYLE,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: Option<HWND>,
    menu: Option<HMENU>,
    instance: Option<HINSTANCE>,
    parameter: Option<*const core::ffi::c_void>,
) -> windows::core::Result<HWND> {
    // SAFETY: the caller supplies the native creation contract; the guard is local to this call.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if previous.0.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let _context = Context(previous);
        let child = style.contains(WS_CHILD);
        let dpi = if child {
            parent.map_or(96, |parent| GetDpiForWindow(parent))
        } else {
            GetDpiForSystem()
        }
        .max(96);
        let coordinate = |value| {
            if value == CW_USEDEFAULT {
                value
            } else {
                scaled(value, dpi, 96)
            }
        };
        let window = CreateWindowExW(
            ex_style,
            class,
            title,
            style,
            coordinate(x),
            coordinate(y),
            coordinate(width),
            coordinate(height),
            parent,
            menu,
            instance,
            parameter,
        )?;
        if child {
            if let Err(error) = retain_bounds(
                window,
                Bounds {
                    x,
                    y,
                    width,
                    height,
                },
            ) {
                let _ = DestroyWindow(window);
                return Err(error);
            }
        } else {
            let actual_dpi = GetDpiForWindow(window).max(96);
            if !SetWindowSubclass(window, Some(rescale), 1, 0).as_bool() {
                let error = windows::core::Error::from_thread();
                let _ = DestroyWindow(window);
                return Err(error);
            }
            if actual_dpi != dpi
                && width != CW_USEDEFAULT
                && height != CW_USEDEFAULT
                && let Err(error) = SetWindowPos(
                    window,
                    None,
                    0,
                    0,
                    scaled(width, actual_dpi, 96),
                    scaled(height, actual_dpi, 96),
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            {
                let _ = DestroyWindow(window);
                return Err(error);
            }
        }
        Ok(window)
    }
}

struct Geometry {
    root: HWND,
    new_dpi: u32,
}

#[derive(Clone, Copy)]
struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Reposition an adapter-created control while keeping its logical DPI baseline current.
/// # Safety
/// The caller owns this live control on the current UI thread.
/// # Errors
/// Returns an invalid-control or native positioning failure.
pub unsafe fn position(window: HWND, bounds: [i32; 4]) -> windows::core::Result<()> {
    let _context = enter(window)?;
    // SAFETY: the private property belongs to the child-lifetime subclass installed above.
    unsafe {
        let pointer = GetPropW(window, w!("TrafficMonitor.rs.NativeUILayout"));
        if pointer.is_invalid() {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ));
        }
        *pointer.0.cast::<Bounds>() = Bounds {
            x: bounds[0],
            y: bounds[1],
            width: bounds[2],
            height: bounds[3],
        };
        MoveWindow(
            window,
            pixels(window, bounds[0]),
            pixels(window, bounds[1]),
            pixels(window, bounds[2]),
            pixels(window, bounds[3]),
            false,
        )
    }
}

fn retain_bounds(window: HWND, bounds: Bounds) -> windows::core::Result<()> {
    // SAFETY: the caller owns this newly created child on the same UI thread. The subclass owns
    // its logical bounds until native destruction; properties are private to this adapter.
    unsafe {
        let pointer = Box::into_raw(Box::new(bounds));
        if !SetWindowSubclass(window, Some(bounds_lifetime), 1, pointer as usize).as_bool() {
            let error = windows::core::Error::from_thread();
            drop(Box::from_raw(pointer));
            return Err(error);
        }
        if let Err(error) = SetPropW(
            window,
            w!("TrafficMonitor.rs.NativeUILayout"),
            Some(HANDLE(pointer.cast())),
        ) {
            let _ = RemoveWindowSubclass(window, Some(bounds_lifetime), 1);
            drop(Box::from_raw(pointer));
            return Err(error);
        }
        Ok(())
    }
}

unsafe extern "system" fn bounds_lifetime(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    pointer: usize,
) -> LRESULT {
    // SAFETY: the uniquely owned Bounds was installed above and is released once, after the
    // native child finishes destruction. No geometry reference is held across native messages.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemovePropW(window, w!("TrafficMonitor.rs.NativeUILayout"));
            let _ = RemoveWindowSubclass(window, Some(bounds_lifetime), id);
            let result = DefSubclassProc(window, message, wp, lp);
            drop(Box::from_raw(pointer as *mut Bounds));
            return result;
        }
        DefSubclassProc(window, message, wp, lp)
    }
}

unsafe extern "system" fn scale_child(child: HWND, parameter: LPARAM) -> BOOL {
    // SAFETY: EnumChildWindows synchronously borrows the stack Geometry; only direct children
    // are resized. Native controls remain responsible for laying out their internal HWNDs.
    unsafe {
        let geometry = &*(parameter.0 as *const Geometry);
        if GetParent(child).unwrap_or_default() == geometry.root {
            let pointer = GetPropW(child, w!("TrafficMonitor.rs.NativeUILayout"));
            if !pointer.is_invalid() {
                let bounds = *pointer.0.cast::<Bounds>();
                let scale = |value| scaled(value, geometry.new_dpi, 96);
                let _ = MoveWindow(
                    child,
                    scale(bounds.x),
                    scale(bounds.y),
                    scale(bounds.width),
                    scale(bounds.height),
                    false,
                );
            }
        }
        BOOL(1)
    }
}

unsafe extern "system" fn rescale(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: the subclass lives on its creating UI thread; WM_DPICHANGED supplies a borrowed
    // suggested rectangle. Synchronous enumeration ends before the stack geometry is released.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, Some(rescale), id);
        }
        if message == WM_DPICHANGED {
            let new_dpi = u32::try_from(wp.0 & 0xffff).unwrap_or(96).max(96);
            let geometry = Geometry {
                root: window,
                new_dpi,
            };
            let _ = EnumChildWindows(
                Some(window),
                Some(scale_child),
                LPARAM((&raw const geometry) as isize),
            );
            let _ = crate::native_ui_font::apply_at_dpi(window, new_dpi);
            if lp.0 != 0 {
                let rect = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    window,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            let _ = RedrawWindow(
                Some(window),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
        DefSubclassProc(window, message, wp, lp)
    }
}
