//! Preserve native STATIC/read-only EDIT rendering while presenting text changes as one frame.
#![allow(
    unsafe_code,
    reason = "owned UI-thread native label subclass and paired buffered-paint resources"
)]
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, RestoreDC, SaveDC,
        },
        UI::{
            Controls::{
                BPBF_COMPATIBLEBITMAP, BeginBufferedPaint, BufferedPaintInit, BufferedPaintUnInit,
                EndBufferedPaint,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                ES_READONLY, EnumChildWindows, GWL_STYLE, GetClassNameW, GetClientRect,
                GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, PRF_CLIENT,
                PRF_ERASEBKGND, SetWindowTextW, WM_ERASEBKGND, WM_NCDESTROY, WM_PAINT,
                WM_PRINTCLIENT, WM_SETREDRAW, WM_SETTEXT, WS_VISIBLE,
            },
        },
    },
    core::{BOOL, PCWSTR},
};

// STATIC control type values from Win32. Other types include icons, images and owner-draw controls.
const STATIC_TYPE_MASK: isize = 0x1f;
const STATIC_LEFT: isize = 0;
const STATIC_CENTER: isize = 1;
const STATIC_RIGHT: isize = 2;
const STATIC_SIMPLE: isize = 11;
const STATIC_LEFT_NO_WRAP: isize = 12;

/// Buffer the native renderer on an owned UI-thread STATIC or read-only EDIT.
/// # Errors
/// Returns the native subclass installation failure.
pub fn install(hwnd: HWND) -> windows::core::Result<()> {
    if crate::native_status::is_installed(hwnd) {
        return Ok(());
    }
    // SAFETY: owned UI-thread STATIC/read-only EDIT; no borrowed callback data escapes.
    unsafe { SetWindowSubclass(hwnd, Some(paint), 1, 0).ok() }
}

/// Install retained text rendering on a dialog's native text labels and read-only edits.
/// Writable edits and non-text STATIC controls keep their native behavior.
/// # Errors
/// Returns the first native subclass-installation failure.
pub fn install_children(parent: HWND) -> windows::core::Result<()> {
    unsafe extern "system" fn child(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: enumeration and style queries are synchronous on the owning UI thread;
        // data borrows the result only for this EnumChildWindows call.
        unsafe {
            let mut name = [0; 32];
            let length = usize::try_from(GetClassNameW(hwnd, &mut name)).unwrap_or(0);
            let class = String::from_utf16_lossy(&name[..length]);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let text_static = class.eq_ignore_ascii_case("STATIC")
                && matches!(
                    style & STATIC_TYPE_MASK,
                    STATIC_LEFT
                        | STATIC_CENTER
                        | STATIC_RIGHT
                        | STATIC_SIMPLE
                        | STATIC_LEFT_NO_WRAP
                );
            let readonly = class.eq_ignore_ascii_case("EDIT") && style & ES_READONLY as isize != 0;
            if (text_static || readonly)
                && let Err(error) = install(hwnd)
            {
                *(data.0 as *mut windows::core::Result<()>) = Err(error);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut result: windows::core::Result<()> = Ok(());
    // SAFETY: the callback borrows result only until this synchronous enumeration completes.
    unsafe {
        let _ = EnumChildWindows(
            Some(parent),
            Some(child),
            LPARAM((&raw mut result) as isize),
        );
    }
    result?;
    crate::native_status::install_dialog_labels(parent)
}

pub(crate) fn remove_buffer(hwnd: HWND) {
    // SAFETY: this adapter removes only its own same-thread buffer subclass, if installed.
    unsafe {
        let _ = RemoveWindowSubclass(hwnd, Some(paint), 1);
    }
}

/// Replace changed text on an installed UI-thread control without intermediate drawing.
/// # Errors
/// Returns the native text replacement failure.
pub fn update(label: HWND, text: &str) -> windows::core::Result<()> {
    let text: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the UI-thread caller owns the live control; strings are copied synchronously.
    unsafe {
        if same_text(label, &text[..text.len() - 1]) {
            return Ok(());
        }
        SetWindowTextW(label, PCWSTR(text.as_ptr()))
    }
}

pub(crate) fn same_text(hwnd: HWND, text: &[u16]) -> bool {
    // SAFETY: same-thread owned control; the buffer includes room for the terminating NUL.
    unsafe {
        if usize::try_from(GetWindowTextLengthW(hwnd)).ok() != Some(text.len()) {
            return false;
        }
        let mut current = vec![0; text.len() + 1];
        GetWindowTextW(hwnd, &mut current);
        &current[..text.len()] == text
    }
}

unsafe extern "system" fn paint(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: the callback belongs to this same-thread live text control. Each native paint lifetime
    // is paired, and WM_PRINTCLIENT renders synchronously into a temporary offscreen DC.
    unsafe {
        match message {
            WM_SETTEXT => {
                // WM_SETTEXT borrows a terminated UTF-16 string until this synchronous return.
                let incoming = PCWSTR(lp.0 as *const u16);
                let text = if incoming.is_null() {
                    &[]
                } else {
                    incoming.as_wide()
                };
                if same_text(hwnd, text) {
                    return LRESULT(1);
                }
                // Native STATIC/EDIT can draw during WM_SETTEXT, before WM_PAINT. Retain the
                // previous frame until the buffered paint is ready. A hidden control (including
                // an externally redraw-disabled one) must retain its own visibility bit.
                let visible = GetWindowLongPtrW(hwnd, GWL_STYLE)
                    & isize::try_from(WS_VISIBLE.0).expect("Win32 visibility style fits isize")
                    != 0;
                if visible {
                    DefSubclassProc(hwnd, WM_SETREDRAW, WPARAM(0), LPARAM(0));
                }
                let result = DefSubclassProc(hwnd, message, wp, lp);
                if visible {
                    DefSubclassProc(hwnd, WM_SETREDRAW, WPARAM(1), LPARAM(0));
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                return result;
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &raw mut ps);
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &raw mut client);
                let mut presented = false;
                if BufferedPaintInit().is_ok() {
                    let mut memory = HDC::default();
                    let buffer = BeginBufferedPaint(
                        dc,
                        &raw const client,
                        BPBF_COMPATIBLEBITMAP,
                        None,
                        &raw mut memory,
                    );
                    if buffer != 0 {
                        let saved = SaveDC(memory);
                        // Native read-only EDIT prints glyphs but needs a separate background
                        // erase; paint both into the buffer before exposing the completed frame.
                        DefSubclassProc(hwnd, WM_ERASEBKGND, WPARAM(memory.0 as usize), LPARAM(0));
                        DefSubclassProc(
                            hwnd,
                            WM_PRINTCLIENT,
                            WPARAM(memory.0 as usize),
                            LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize),
                        );
                        if saved != 0 {
                            let _ = RestoreDC(memory, saved);
                        }
                        let _ = EndBufferedPaint(buffer, true);
                        presented = true;
                    }
                    let _ = BufferedPaintUnInit();
                }
                if !presented {
                    // Allocation failure still renders current native text instead of leaving
                    // a stale reading after BeginPaint validates the update region.
                    DefSubclassProc(hwnd, WM_ERASEBKGND, WPARAM(dc.0 as usize), LPARAM(0));
                    DefSubclassProc(
                        hwnd,
                        WM_PRINTCLIENT,
                        WPARAM(dc.0 as usize),
                        LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize),
                    );
                }
                let _ = EndPaint(hwnd, &raw const ps);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(paint), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}
