//! Optional legacy BMP masks, decoded and scaled by WIC before native region creation.
use crate::rendering::{Apartment, hit_mask::Mask};
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, GENERIC_READ},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, IWICBitmap, IWICImagingFactory,
            WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
            WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{Error, PCWSTR, Result},
};

const RGB_CHANNELS: u32 = 3;
const MASK_RGB_THRESHOLD: u32 = 128;
const BYTES_PER_PIXEL: u32 = 4;

#[cfg(test)]
mod tests;

pub(super) struct MaskImage {
    bitmap: IWICBitmap,
    factory: IWICImagingFactory,
    // WIC objects are released before this guard, including during partial initialization.
    _apartment: Apartment,
}
impl MaskImage {
    pub fn load(path: &Path) -> Result<Self> {
        let apartment = Apartment::new()?;
        let path: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: WIC copies the pixels into its cache; no file or borrowed buffers escape.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = factory.CreateDecoderFromFilename(
                PCWSTR(path.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = factory.CreateFormatConverter()?;
            // Masks historically ignore alpha. Remove it before interpolation so transparent
            // but bright RGB pixels still contribute to the mask's coverage.
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGR,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let bitmap = factory.CreateBitmapFromSource(&converter, WICBitmapCacheOnLoad)?;
            Ok(Self {
                bitmap,
                factory,
                _apartment: apartment,
            })
        }
    }

    pub fn coverage(&self, width: i32, height: i32) -> Result<Mask> {
        let invalid_size = || Error::from_hresult(E_INVALIDARG);
        let w = u32::try_from(width).map_err(|_| invalid_size())?;
        let h = u32::try_from(height).map_err(|_| invalid_size())?;
        let stride = w.checked_mul(BYTES_PER_PIXEL).ok_or_else(invalid_size)?;
        let length = stride.checked_mul(h).ok_or_else(invalid_size)?;
        let mut pixels = vec![0; length as usize];
        // SAFETY: scaler borrows the owned cached bitmap and copies exactly stride*height bytes.
        unsafe {
            let scaler = self.factory.CreateBitmapScaler()?;
            scaler.Initialize(&self.bitmap, w, h, WICBitmapInterpolationModeFant)?;
            scaler.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
        }
        let mut mask = Mask::empty(width, height);
        for (coverage, pixel) in mask.pixels.iter_mut().zip(pixels.as_chunks::<4>().0) {
            let sum = u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2]);
            *coverage = u8::from(sum / RGB_CHANNELS > MASK_RGB_THRESHOLD);
        }
        Ok(mask)
    }
}
