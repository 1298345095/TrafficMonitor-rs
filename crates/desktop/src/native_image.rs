//! WIC conversion of borrowed shell icons into owned PNG bytes for UI adapters.
#![allow(
    unsafe_code,
    reason = "thread-local WIC interfaces and synchronous icon/stream borrows"
)]
use crate::rendering::Apartment;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
            IWICImagingFactory, WICBitmapEncoderNoCache,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, STREAM_SEEK_END, STREAM_SEEK_SET},
        UI::{Shell::SHCreateMemStream, WindowsAndMessaging::HICON},
    },
    core::{Error, Result},
};

#[cfg(test)]
mod tests;

/// Copy an icon into a PNG without taking ownership of the input HICON.
/// # Errors
/// Returns the WIC, COM or stream error if conversion cannot complete.
pub fn encode_icon_png(icon: HICON) -> Result<Vec<u8>> {
    let _apartment = Apartment::new()?;
    // SAFETY: the caller keeps the borrowed icon live for this synchronous conversion.
    // All COM interfaces and the bitmap are released before the thread's apartment guard.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromHICON(icon)?;
        let (mut width, mut height) = (0, 0);
        bitmap.GetSize(&raw mut width, &raw mut height)?;
        let stream = SHCreateMemStream(None).ok_or_else(Error::from_thread)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&raw mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| Error::new(E_FAIL, "WIC returned no PNG frame"))?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&raw mut format)?;
        // The Windows PNG encoder supports straight BGRA, preserving partial transparency.
        if format != GUID_WICPixelFormat32bppBGRA {
            return Err(Error::new(E_FAIL, "PNG encoder did not accept BGRA"));
        }
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&raw mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let size = u32::try_from(size).map_err(|_| Error::from_hresult(E_INVALIDARG))?;
        let mut bytes = vec![0; size as usize];
        let mut read = 0;
        stream
            .Read(bytes.as_mut_ptr().cast(), size, Some(&raw mut read))
            .ok()?;
        if read != size {
            return Err(Error::new(E_FAIL, "Incomplete WIC PNG stream"));
        }
        Ok(bytes)
    }
}
