//! Scoped native DPI context for metadata observations by the `WinUI` adapter.
#![allow(unsafe_code, reason = "scoped Win32 thread DPI context")]
use windows::Win32::{
    Foundation::HWND,
    UI::HiDpi::{
        DPI_AWARENESS_CONTEXT, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
    },
};

/// A UI-thread DPI context restored automatically when its scope ends.
pub struct Context(DPI_AWARENESS_CONTEXT);

/// Enter this window's native coordinate context for UI construction or geometry queries.
/// # Errors
/// Returns a native context-query/switch failure.
pub fn enter(window: HWND) -> windows_result::Result<Context> {
    // SAFETY: the returned guard restores this same calling thread before its scope ends.
    unsafe {
        let previous = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(window));
        if previous.0.is_null() {
            Err(windows_result::Error::from_thread())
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
