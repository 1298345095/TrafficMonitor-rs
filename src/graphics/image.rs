//! WIC decoding with a lexical COM lifetime. The canvas file loader retains its
//! WIC factory in TLS until thread exit; native isolated-desktop callers must be
//! able to release the graphics apartment before restoring their desktop.

use std::{os::windows::ffi::OsStrExt, path::Path};

use windows_canvas::{AlphaMode, Bitmap, DrawingSession};
use windows_graphics::{
    Win32::{
        Foundation::{E_INVALIDARG, E_OUTOFMEMORY, GENERIC_READ},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
            IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
            WICDecodeMetadataCacheOnDemand,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{Error, PCWSTR, Result},
};

pub(super) fn load_bitmap(
    session: &DrawingSession<'_>,
    path: &Path,
    alpha: AlphaMode,
) -> Result<Bitmap> {
    let mut filename: Vec<u16> = path.as_os_str().encode_wide().collect();
    if filename.contains(&0) {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    filename.push(0);

    // SAFETY: the caller's Shared owns an initialized apartment. Every WIC
    // interface is a local and is released on every return path before that
    // apartment can end. Filename and pixel buffers outlive their native calls.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(
            PCWSTR(filename.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let source = decoder.GetFrame(0)?;
        let converter = factory.CreateFormatConverter()?;
        // Legacy SRCCOPY backgrounds preserve RGB even when BMP V5 supplies a
        // zero alpha byte. Ignore source alpha before any premultiplication.
        let pixel_format = match alpha {
            AlphaMode::Premultiplied => GUID_WICPixelFormat32bppPBGRA,
            AlphaMode::Ignore => GUID_WICPixelFormat32bppBGRA,
        };
        converter.Initialize(
            &source,
            &pixel_format,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
        let (mut width, mut height) = (0_u32, 0_u32);
        converter.GetSize(&mut width, &mut height)?;
        if width == 0 || height == 0 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        let stride = width
            .checked_mul(4)
            .ok_or_else(|| Error::from_hresult(E_INVALIDARG))?;
        // WIC's CopyPixels buffer length is a u32, even on the x64 target.
        let length = stride
            .checked_mul(height)
            .ok_or_else(|| Error::from_hresult(E_INVALIDARG))? as usize;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(length)
            .map_err(|_| Error::from_hresult(E_OUTOFMEMORY))?;
        pixels.resize(length, 0);
        converter.CopyPixels(std::ptr::null(), stride, &mut pixels)?;

        // The canvas upload copies BGRA with the selected alpha mode at 96 DPI.
        // Embedded image resolution therefore cannot change source-pixel crops.
        session.create_bitmap_with_alpha(&pixels, width, height, alpha)
    }
}
