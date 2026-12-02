//! Owned embedded icons. Loading these resources does not register any Shell icon.
#![allow(
    unsafe_code,
    reason = "owned Win32 HICON resources and read-only theme query"
)]
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, LR_DEFAULTCOLOR,
};

pub struct TrayIcons([HICON; 6]);
impl TrayIcons {
    /// # Errors
    /// Reports corrupt ICO directories or native icon allocation failures.
    pub fn load() -> Result<Self, String> {
        let bytes: [&[u8]; 6] = [
            include_bytes!("../../../../assets/tray/0.ico"),
            include_bytes!("../../../../assets/tray/1.ico"),
            include_bytes!("../../../../assets/tray/2.ico"),
            include_bytes!("../../../../assets/tray/3.ico"),
            include_bytes!("../../../../assets/tray/4.ico"),
            include_bytes!("../../../../assets/tray/5.ico"),
        ];
        let mut icons = Self([HICON::default(); 6]);
        for (slot, bytes) in icons.0.iter_mut().zip(bytes) {
            let image = icon_image(bytes)?;
            // SAFETY: validated ICO image bytes live through the synchronous decoder; the returned
            // handle is owned here (no LR_SHARED) and destroyed once after Shell teardown.
            *slot = unsafe {
                CreateIconFromResourceEx(image, true, 0x0003_0000, 16, 16, LR_DEFAULTCOLOR)
            }
            .map_err(|e| e.to_string())?;
        }
        Ok(icons)
    }
    #[must_use]
    pub fn get(&self, index: u8) -> Option<HICON> {
        self.0.get(usize::from(index)).copied()
    }
}
impl Drop for TrayIcons {
    fn drop(&mut self) {
        for icon in self.0 {
            if !icon.is_invalid() {
                // SAFETY: each non-shared handle was created above and is released exactly once.
                let _ = unsafe { DestroyIcon(icon) };
            }
        }
    }
}

fn icon_image(bytes: &[u8]) -> Result<&[u8], String> {
    let invalid = || "Invalid embedded tray ICO resource".to_owned();
    if bytes.get(..4) != Some(&[0, 0, 1, 0]) {
        return Err(invalid());
    }
    let count = u16::from_le_bytes(
        bytes
            .get(4..6)
            .ok_or_else(invalid)?
            .try_into()
            .map_err(|_| invalid())?,
    );
    let entries = bytes
        .get(6..6 + usize::from(count) * 16)
        .ok_or_else(invalid)?;
    let entry = entries
        .as_chunks::<16>()
        .0
        .iter()
        .min_by_key(|e| {
            let width = if e[0] == 0 { 256 } else { u16::from(e[0]) };
            (
                width.abs_diff(16),
                std::cmp::Reverse(u16::from_le_bytes([e[6], e[7]])),
            )
        })
        .ok_or_else(invalid)?;
    let size = usize::try_from(u32::from_le_bytes(
        entry[8..12].try_into().map_err(|_| invalid())?,
    ))
    .map_err(|_| invalid())?;
    let offset = usize::try_from(u32::from_le_bytes(
        entry[12..16].try_into().map_err(|_| invalid())?,
    ))
    .map_err(|_| invalid())?;
    bytes
        .get(offset..offset.checked_add(size).ok_or_else(invalid)?)
        .ok_or_else(invalid)
}

/// Reads the same `SystemUsesLightTheme` value as fixed Lite; never changes system preferences.
#[must_use]
pub fn system_light() -> bool {
    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        core::w,
    };
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: writable DWORD buffer has the declared size; static key/value names are terminated.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    status.is_ok() && value != 0
}
