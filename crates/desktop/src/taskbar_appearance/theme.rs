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
    pub fn read() -> Self {
        use crate::registry::current_user_dword;
        let light = current_user_dword(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "SystemUsesLightTheme",
        )
        .unwrap_or(1);
        let accent = current_user_dword(r"Software\Microsoft\Windows\DWM", "ColorizationColor")
            .unwrap_or(0xff_00_78_d7);
        Self {
            light: light != 0,
            accent: ((accent >> 16) & 255) | (accent & 0xff00) | ((accent & 255) << 16),
        }
    }
}
