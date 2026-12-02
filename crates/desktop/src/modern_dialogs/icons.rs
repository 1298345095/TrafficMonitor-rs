//! Copies a borrowed shell HICON into immutable WIC-encoded PNG bytes for `WinUI`.
use windows::Win32::UI::WindowsAndMessaging::HICON;

pub fn encode(icon: HICON) -> windows_result::Result<windows_reactor::EncodedImage> {
    traffic_monitor_rs::native_image::encode_icon_png(icon).map(windows_reactor::EncodedImage::new)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_shell_icon_is_copied_into_owned_png_bytes() {
        use windows::Win32::UI::WindowsAndMessaging::{IDI_APPLICATION, LoadIconW};
        // SAFETY: the shared system icon is borrowed; encode never destroys the input HICON.
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap();
        let encoded = super::encode(icon).unwrap();
        assert!(encoded.as_bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
        let second = super::encode(icon).unwrap();
        assert_eq!(encoded.as_bytes(), second.as_bytes());
    }
}
