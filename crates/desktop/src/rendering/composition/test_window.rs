use super::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_strings::w;
/// Hidden fixture only; never activates or shows a window on the input desktop.
pub(crate) struct Window(pub HWND);
impl Window {
    pub fn new() -> Self {
        // SAFETY: the system class outlives the hidden HWND; this thread owns its complete lifetime.
        Self(unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                w!("GPU renderer test"),
                WS_POPUP,
                0,
                0,
                800,
                600,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        })
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: dropped after the fixture's composition owner; the HWND was never shown.
        unsafe {
            DestroyWindow(self.0).unwrap();
        }
    }
}
