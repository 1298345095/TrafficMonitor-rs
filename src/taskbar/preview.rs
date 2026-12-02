//! The HDC preview API is an offscreen WIC adapter, never the live presentation backend.
use super::{Axis, paint};
use crate::{
    display_settings::DisplayContent,
    rendering::{Apartment, TextEngine, draw_frame},
    taskbar_appearance::GraphHistory,
};
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{
                Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1CreateFactory, ID2D1Factory,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HDC, SetDIBitsToDevice},
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapCacheOnLoad,
            },
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{Error, Result},
};

#[allow(
    clippy::cast_precision_loss,
    reason = "validated preview DPI becomes native Direct2D f32"
)]
pub(super) fn draw(
    dc: HDC,
    bounds: RECT,
    dpi: u32,
    content: &DisplayContent,
    history: &GraphHistory,
    engine: &TextEngine,
) -> Result<()> {
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    if width <= 0 || height <= 0 || !(48..=960).contains(&dpi) {
        return Err(Error::new(
            windows::Win32::Foundation::E_INVALIDARG,
            "invalid taskbar preview size or DPI",
        ));
    }
    let _apartment = Apartment::new()?;
    let layout = paint::measure_layout(engine, dpi, content, Axis::Horizontal, height)
        .map_err(|e| Error::new(windows::Win32::Foundation::E_FAIL, e))?;
    // SAFETY: all WIC/Direct2D interfaces and initialized buffers stay on this calling thread;
    // caller retains its DC throughout the final synchronous preview copy.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let bitmap = wic.CreateBitmap(
            u32::try_from(width).unwrap(),
            u32::try_from(height).unwrap(),
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )?;
        let target = factory.CreateWicBitmapRenderTarget(
            &bitmap,
            &D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                ..Default::default()
            },
        )?;
        draw_frame(&target, || {
            paint::draw(
                &target,
                RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                },
                engine,
                dpi,
                layout,
                content,
                history,
                true,
            )
        })?;
        let mut pixels =
            vec![0; usize::try_from(width).unwrap() * usize::try_from(height).unwrap() * 4];
        bitmap.CopyPixels(
            std::ptr::null(),
            u32::try_from(width).unwrap() * 4,
            &mut pixels,
        )?;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap(),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        if SetDIBitsToDevice(
            dc,
            bounds.left,
            bounds.top,
            u32::try_from(width).unwrap(),
            u32::try_from(height).unwrap(),
            0,
            0,
            0,
            u32::try_from(height).unwrap(),
            pixels.as_ptr().cast(),
            &raw const info,
            DIB_RGB_COLORS,
        ) == 0
        {
            return Err(Error::from_thread());
        }
    }
    Ok(())
}
