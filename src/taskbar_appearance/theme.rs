//! Read-only current-user theme boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeState {
    pub light: bool,
    pub accent: u32,
}
impl Default for ThemeState {
    fn default() -> Self {
        Self {
            light: true,
            accent: 0xd7_78_00,
        }
    }
}
impl ThemeState {
    #[must_use]
    #[allow(
        unsafe_code,
        reason = "read-only current-user theme DWORDs into initialized stack buffers"
    )]
    pub fn read() -> Self {
        use windows::{
            Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            core::w,
        };
        let mut light = 1_u32;
        let mut accent = 0xff_00_78_d7_u32;
        let mut bytes = 4_u32;
        // SAFETY: both outputs are initialized DWORDs, with exact buffer sizes and static key names.
        unsafe {
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut light).cast()),
                Some(&raw mut bytes),
            );
            bytes = 4;
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\DWM"),
                w!("ColorizationColor"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut accent).cast()),
                Some(&raw mut bytes),
            );
        }
        Self {
            light: light != 0,
            accent: ((accent >> 16) & 255) | (accent & 0xff00) | ((accent & 255) << 16),
        }
    }
}
