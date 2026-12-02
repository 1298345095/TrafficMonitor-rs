//! Opaque GPU background underneath a window's standard child controls.
#![allow(
    unsafe_code,
    reason = "same-thread composition submission to an owned HWND"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::rendering::{canvas_color, composition::Surface};
use windows::Win32::Foundation::HWND;
use windows_result::Result;

#[cfg(test)]
mod tests;

pub struct Renderer {
    surface: Surface,
    last: Option<Frame>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Frame {
    size: (u32, u32),
    dpi: u32,
    color: u32,
}
impl Default for Renderer {
    fn default() -> Self {
        Self {
            surface: Surface::below_children(),
            last: None,
        }
    }
}
impl Renderer {
    /// Present a changed background; return whether a GPU update was submitted.
    /// Unchanged frames reuse their retained surface, unless the device is invalid.
    /// # Safety
    /// Retain this same-thread HWND through submission and detach before it is destroyed.
    /// Use one HWND per renderer, detaching before switching to another HWND.
    /// The parent must retain system redirection for its standard child controls.
    /// # Errors
    /// Returns a GPU initialization or submission failure.
    pub unsafe fn present(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        dpi: u32,
        color: u32,
    ) -> Result<bool> {
        if size.0 == 0 || size.1 == 0 {
            return Ok(false);
        }
        let frame = Frame { size, dpi, color };
        if self.last == Some(frame) && self.surface.is_valid() {
            return Ok(false);
        }
        let background = canvas_color(color);
        // SAFETY: the owner retains the HWND and this frozen color through device-loss retries.
        unsafe {
            self.surface.render(hwnd, size, dpi, 255, |canvas, _| {
                canvas.clear(background);
                Ok(())
            })?;
        }
        self.last = Some(frame);
        Ok(true)
    }
    /// Release the below-children composition target before its HWND is destroyed.
    pub fn detach(&mut self) {
        self.surface.detach();
        self.last = None;
    }
}
