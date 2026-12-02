//! Composition visuals retain rectangular USER hit testing even over transparent pixels.
use super::{
    DpiContext, GetParent, GetWindow, HWND, IsWindowVisible, SetWindowPos, TaskbarDisplay, failure,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDPREV, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

impl TaskbarDisplay {
    /// The owned monitor's actual pointer target, including its transparent background.
    #[must_use]
    pub fn interaction_window(&self) -> HWND {
        self.window
    }

    pub(super) fn sync_input(&self) -> Result<bool, String> {
        let _context = DpiContext::enter(self.dpi_context)?;
        // SAFETY: only metadata of our state-bearing visual is read before ordering it.
        if !self.owns_window() || unsafe { GetParent(self.window).ok() } != Some(self.parent) {
            return Ok(false);
        }
        let mut previous = None;
        let mut changed = false;
        for window in self.ranking_area().into_iter().chain(Some(self.window)) {
            // SAFETY: keep only our reserved windows above their legacy shell siblings.
            unsafe {
                if IsWindowVisible(window).as_bool()
                    && GetWindow(window, GW_HWNDPREV).ok() != previous
                {
                    SetWindowPos(
                        window,
                        Some(previous.unwrap_or(HWND_TOP)),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )
                    .map_err(|e| failure("order taskbar pointer targets", e))?;
                    changed = true;
                }
            }
            previous = Some(window);
        }
        Ok(changed)
    }
}
