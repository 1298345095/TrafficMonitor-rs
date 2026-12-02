//! Pumps controller messages and publishes value snapshots to `WinUI`.
use super::state::WindowState;
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage},
};
pub(super) fn run(state: &WindowState, hwnd: HWND) -> windows_result::Result<()> {
    let mut message = MSG::default();
    loop {
        // SAFETY: this thread owns the unfiltered queue and initialized message buffer.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0;
        if result == -1 {
            return Err(windows_result::Error::from_thread());
        }
        if result == 0 {
            break;
        }
        // SAFETY: GetMessageW supplied the message; no legacy modeless forms remain.
        unsafe {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
        state.poll_updates();
        state.finish_deferred_import_exit(hwnd);
        if let Some(ui) = state.modern.ui.borrow().as_ref() {
            ui.publish(state.modern_snapshot());
        }
    }
    Ok(())
}
