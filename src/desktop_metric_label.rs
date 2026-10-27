//! Preserve the native STATIC renderer while presenting each changed metric as one frame.
#![allow(
    unsafe_code,
    reason = "owned UI-thread native label subclass and paired buffered-paint resources"
)]
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT},
        UI::{
            Controls::{
                BPBF_COMPATIBLEBITMAP, BeginBufferedPaint, BufferedPaintInit, BufferedPaintUnInit,
                EndBufferedPaint,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
                PRF_CLIENT, PRF_ERASEBKGND, SendMessageW, SetWindowTextW, WM_ERASEBKGND,
                WM_NCDESTROY, WM_PAINT, WM_PRINTCLIENT, WM_SETREDRAW, WS_VISIBLE,
            },
        },
    },
    core::PCWSTR,
};

/// Buffer the native STATIC renderer on an owned UI-thread label.
/// # Errors
/// Returns the native subclass installation failure.
pub fn install(hwnd: HWND) -> windows::core::Result<()> {
    // SAFETY: install only on owned UI-thread STATICs; no callback data or borrowed pointers escape.
    unsafe { SetWindowSubclass(hwnd, Some(paint), 1, 0).ok() }
}

/// Replace changed text on an owned UI-thread control without intermediate drawing.
/// # Errors
/// Returns the native text replacement failure.
/// # Panics
/// Panics if the Win32 visible-style flag cannot fit a pointer-sized integer.
/// The flag fits on every supported Windows target.
pub fn update(label: HWND, text: &str) -> windows::core::Result<()> {
    let text: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the UI-thread caller owns the live control; strings are copied synchronously.
    unsafe {
        if usize::try_from(GetWindowTextLengthW(label)).ok() == Some(text.len() - 1) {
            let mut current = vec![0; text.len()];
            GetWindowTextW(label, &mut current);
            if current == text {
                return Ok(());
            }
        }
        // STATIC can draw synchronously during WM_SETTEXT. Suppress that intermediate frame,
        // then schedule our buffered WM_PAINT. Preserve the child's own visibility bit even
        // when its parent is hidden; WM_SETREDRAW(TRUE) would otherwise reveal a hidden child.
        let visible = GetWindowLongPtrW(label, GWL_STYLE)
            & isize::try_from(WS_VISIBLE.0).expect("style fits")
            != 0;
        if visible {
            SendMessageW(label, WM_SETREDRAW, Some(WPARAM(0)), None);
        }
        let result = SetWindowTextW(label, PCWSTR(text.as_ptr()));
        if visible {
            SendMessageW(label, WM_SETREDRAW, Some(WPARAM(1)), None);
        }
        let _ = InvalidateRect(Some(label), None, false);
        result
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
    // SAFETY: the callback belongs to this same-thread live STATIC. Each native paint lifetime
    // is paired, and WM_PRINTCLIENT renders synchronously into a temporary offscreen DC.
    unsafe {
        match message {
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
                        DefSubclassProc(
                            hwnd,
                            WM_PRINTCLIENT,
                            WPARAM(memory.0 as usize),
                            LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize),
                        );
                        let _ = EndBufferedPaint(buffer, true);
                        presented = true;
                    }
                    let _ = BufferedPaintUnInit();
                }
                if !presented {
                    // Allocation failure still renders current native text instead of leaving
                    // a stale reading after BeginPaint validates the update region.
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
