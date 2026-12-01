//! Copies a borrowed shell HICON into immutable PNG bytes for `WinUI`.
#![allow(
    unsafe_code,
    reason = "GDI+ and IStream buffers are owned and disposed synchronously on the UI thread"
)]
use windows::{
    Win32::{
        Graphics::GdiPlus::{
            GdipCreateBitmapFromHICON, GdipDisposeImage, GdipSaveImageToStream, GdiplusShutdown,
            GdiplusStartup, GdiplusStartupInput, GpImage, Ok as GdiOk, Status,
        },
        System::Com::STREAM_SEEK_SET,
        UI::{Shell::SHCreateMemStream, WindowsAndMessaging::HICON},
    },
    core::{Error, GUID},
};
fn check(value: Status) -> windows::core::Result<()> {
    if value == GdiOk {
        Ok(())
    } else {
        Err(Error::new(
            windows::Win32::Foundation::E_FAIL,
            format!("GDI+ {}", value.0),
        ))
    }
}
struct Runtime(usize);
impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: the image is dropped before this runtime.
        unsafe {
            GdiplusShutdown(self.0);
        }
    }
}
struct Bitmap(*mut GpImage);
impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: sole owner of the image returned by GDI+.
        unsafe {
            GdipDisposeImage(self.0);
        }
    }
}
pub fn encode(icon: HICON) -> windows::core::Result<windows_reactor::EncodedImage> {
    // SAFETY: icon is borrowed for this call; startup, image and stream have local owners.
    unsafe {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        check(GdiplusStartup(
            &raw mut token,
            &raw const input,
            std::ptr::null_mut(),
        ))?;
        let _runtime = Runtime(token);
        let mut bitmap = std::ptr::null_mut();
        check(GdipCreateBitmapFromHICON(icon, &raw mut bitmap))?;
        let bitmap = Bitmap(bitmap.cast());
        let stream = SHCreateMemStream(None).ok_or_else(Error::from_thread)?;
        let png: GUID = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        check(GdipSaveImageToStream(
            bitmap.0,
            &stream,
            &raw const png,
            std::ptr::null(),
        ))?;
        let mut size = 0;
        stream.Seek(
            0,
            windows::Win32::System::Com::STREAM_SEEK_END,
            Some(&raw mut size),
        )?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let size = u32::try_from(size)
            .map_err(|_| Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG))?;
        let mut bytes = vec![0; size as usize];
        let mut read = 0;
        stream
            .Read(bytes.as_mut_ptr().cast(), size, Some(&raw mut read))
            .ok()?;
        if read != size {
            return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
        }
        Ok(windows_reactor::EncodedImage::new(bytes))
    }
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
