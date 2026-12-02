#![allow(
    unsafe_code,
    reason = "thread-owned Direct2D skin frames and Win32 mask handles"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::{
    display_settings::DisplayContent,
    skins::{LegacySkin, PngRenderer, SkinSettings, Surface},
};
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, HALFTONE, HBITMAP, SRCCOPY, SelectObject,
            SetBrushOrgEx, SetStretchBltMode, StretchBlt,
        },
        UI::WindowsAndMessaging::{IMAGE_BITMAP, LR_CREATEDIBSECTION, LR_LOADFROMFILE, LoadImageW},
    },
    core::PCWSTR,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{display_settings::MonitorItem, skins::SkinFont};

    fn pixels(skin: &NativeSkin, content: &DisplayContent, dpi: u32) -> Vec<u32> {
        let window = crate::rendering::composition::test_window::Window::new();
        let mut surface = crate::rendering::composition::Surface::new();
        surface.capture_frames();
        let (width, height) = skin.pixel_size(dpi).unwrap();
        // SAFETY: this fixture retains its hidden HWND through the complete GPU update and readback.
        unsafe {
            surface
                .render(
                    window.0,
                    (
                        u32::try_from(width).unwrap(),
                        u32::try_from(height).unwrap(),
                    ),
                    dpi,
                    255,
                    |target, generation| skin.draw_gpu(target, generation, content, dpi),
                )
                .unwrap();
        }
        surface
            .pixels()
            .chunks_exact(4)
            .map(|p| u32::from_le_bytes(p.try_into().unwrap()))
            .collect()
    }

    #[test]
    fn bmp_rate_precision_depends_on_the_measured_width_with_the_rendered_font_and_dpi() {
        let mut model =
            LegacySkin::read(std::path::Path::new("tests/fixtures/skins/legacy03")).unwrap();
        model
            .small
            .items
            .retain(|p| p.item == Some(MonitorItem::Download));
        model.small.items[0].x = 4;
        let settings = SkinSettings {
            font: Some(SkinFont {
                name: "Consolas".into(),
                points: 10,
                style: 0,
            }),
            labels: Some([String::new(), "RX ".into(), String::new(), String::new()]),
            ..Default::default()
        };
        let mut skin = NativeSkin::load(model, settings).unwrap();
        let precise = DisplayContent::for_render_test(MonitorItem::Download, "104.1 KiB/s");
        let integer = DisplayContent::for_render_test(MonitorItem::Download, "104 KiB/s");
        for dpi in [96, 144, 192] {
            for align in 0..=3 {
                skin.model.small.items[0].align = align;
                skin.model.small.items[0].width = 94;
                assert!(
                    pixels(&skin, &precise, dpi) == pixels(&skin, &integer, dpi),
                    "overflow must render the integer rate: dpi={dpi}, align={align}"
                );
                skin.model.small.items[0].width = 200;
                assert!(
                    pixels(&skin, &precise, dpi) != pixels(&skin, &integer, dpi),
                    "a fitting rate must retain its decimal: dpi={dpi}, align={align}"
                );
            }
        }
        assert_eq!(precise.items()[0].value, "104.1 KiB/s");
    }
}

pub(super) struct NativeSkin {
    pub model: LegacySkin,
    pub settings: SkinSettings,
    bmp: Option<crate::skins::direct2d::Renderer>,
    png: Option<PngRenderer>,
    mask_large: Option<Bitmap>,
    mask_small: Option<Bitmap>,
}
struct Bitmap {
    handle: HBITMAP,
    width: i32,
    height: i32,
}
impl Bitmap {
    fn load(path: &std::path::Path) -> windows::core::Result<Self> {
        use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
        let path: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: LoadImage copies a live nul-terminated path; the returned handle is owned here.
        let handle = unsafe {
            LoadImageW(
                None,
                PCWSTR(path.as_ptr()),
                IMAGE_BITMAP,
                0,
                0,
                LR_LOADFROMFILE | LR_CREATEDIBSECTION,
            )?
        };
        let handle = HBITMAP(handle.0);
        let mut bitmap = BITMAP::default();
        // SAFETY: the output is a correctly sized BITMAP and the live handle identifies a bitmap.
        if unsafe {
            GetObjectW(
                handle.into(),
                i32::try_from(std::mem::size_of::<BITMAP>()).expect("BITMAP fits"),
                Some((&raw mut bitmap).cast()),
            )
        } == 0
        {
            unsafe {
                let _ = DeleteObject(handle.into());
            }
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self {
            handle,
            width: bitmap.bmWidth,
            height: bitmap.bmHeight,
        })
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: every paint restores the previous selection before returning.
        unsafe {
            let _ = DeleteObject(self.handle.into());
        }
    }
}
impl NativeSkin {
    pub fn pixel_size(&self, dpi: u32) -> windows::core::Result<(i32, i32)> {
        crate::skins::direct2d::pixel_size(&self.model, &self.settings, dpi)
    }
    pub fn draw_gpu(
        &self,
        target: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
        generation: u64,
        content: &DisplayContent,
        dpi: u32,
    ) -> windows::core::Result<()> {
        let renderer = self.bmp.as_ref().ok_or_else(|| {
            windows::core::Error::new(
                windows::Win32::Foundation::E_INVALIDARG,
                "当前皮肤不使用 GPU 绘制路径",
            )
        })?;
        renderer.draw_gpu(
            target,
            generation,
            &self.model,
            &self.settings,
            content,
            dpi,
        )
    }
    pub fn load(model: LegacySkin, settings: SkinSettings) -> windows::core::Result<Self> {
        Ok(Self {
            bmp: if model.png {
                None
            } else {
                Some(crate::skins::direct2d::Renderer::new(&model)?)
            },
            png: if model.png {
                Some(PngRenderer::new(&model)?)
            } else {
                None
            },
            mask_large: Bitmap::load(&model.directory.join("background_mask_l.bmp")).ok(),
            mask_small: Bitmap::load(&model.directory.join("background_mask.bmp")).ok(),
            model,
            settings,
        })
    }
    #[allow(
        clippy::too_many_lines,
        reason = "mask DC selections and ownership transfer are paired in one scope"
    )]
    pub fn region(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        dpi: u32,
    ) -> windows::core::Result<()> {
        use windows::Win32::Graphics::Gdi::{
            CombineRgn, CreateCompatibleBitmap, CreateRectRgn, GetDC, GetPixel, GetRgnBox,
            NULLREGION, RGN_OR, ReleaseDC, SetWindowRgn,
        };
        let layout = self.model.layout(self.settings.large);
        let scale = |n: i32| n * i32::try_from(dpi).unwrap_or(96) / 96;
        let (width, height) = (scale(layout.width), scale(layout.height));
        let mask = if self.settings.large {
            &self.mask_large
        } else {
            &self.mask_small
        };
        // SAFETY: all DCs, temporary selections, bitmaps and regions are paired on the UI thread.
        // SetWindowRgn transfers a successful region to Windows; failure retains ownership here.
        unsafe {
            let region = CreateRectRgn(
                0,
                0,
                if mask.is_some() { 0 } else { width },
                if mask.is_some() { 0 } else { height },
            );
            if region.is_invalid() {
                return Err(windows::core::Error::from_thread());
            }
            if let Some(mask) = mask {
                let dc = GetDC(Some(hwnd));
                let source = CreateCompatibleDC(Some(dc));
                let target = CreateCompatibleDC(Some(dc));
                let scaled = CreateCompatibleBitmap(dc, width, height);
                if dc.is_invalid()
                    || source.is_invalid()
                    || target.is_invalid()
                    || scaled.is_invalid()
                {
                    let _ = DeleteDC(source);
                    let _ = DeleteDC(target);
                    let _ = DeleteObject(scaled.into());
                    ReleaseDC(Some(hwnd), dc);
                    let _ = DeleteObject(region.into());
                    return Err(windows::core::Error::from_thread());
                }
                let previous_source = SelectObject(source, mask.handle.into());
                let previous_target = SelectObject(target, scaled.into());
                SetStretchBltMode(target, HALFTONE);
                let _ = SetBrushOrgEx(target, 0, 0, None);
                let stretched = StretchBlt(
                    target,
                    0,
                    0,
                    width,
                    height,
                    Some(source),
                    0,
                    0,
                    mask.width,
                    mask.height,
                    SRCCOPY,
                );
                if stretched.as_bool() {
                    let opaque = |x, y| {
                        let color = GetPixel(target, x, y).0;
                        ((color & 255) + ((color >> 8) & 255) + ((color >> 16) & 255)) / 3 > 128
                    };
                    for y in 0..height {
                        let mut x = 0;
                        while x < width {
                            while x < width && !opaque(x, y) {
                                x += 1;
                            }
                            let left = x;
                            while x < width && opaque(x, y) {
                                x += 1;
                            }
                            if left < x {
                                let run = CreateRectRgn(left, y, x, y + 1);
                                CombineRgn(Some(region), Some(region), Some(run), RGN_OR);
                                let _ = DeleteObject(run.into());
                            }
                        }
                    }
                }
                SelectObject(source, previous_source);
                SelectObject(target, previous_target);
                let _ = DeleteObject(scaled.into());
                let _ = DeleteDC(source);
                let _ = DeleteDC(target);
                ReleaseDC(Some(hwnd), dc);
                let mut bounds = RECT::default();
                if !stretched.as_bool() || GetRgnBox(region, &raw mut bounds) == NULLREGION {
                    let _ = DeleteObject(region.into());
                    let fallback = CreateRectRgn(0, 0, width, height);
                    if SetWindowRgn(hwnd, Some(fallback), true) == 0 {
                        let _ = DeleteObject(fallback.into());
                        return Err(windows::core::Error::from_thread());
                    }
                    return Ok(());
                }
            }
            if SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
                return Err(windows::core::Error::from_thread());
            }
        }
        Ok(())
    }
    pub fn update_layer(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        content: &DisplayContent,
        dpi: u32,
        alpha: u8,
    ) -> windows::core::Result<()> {
        use windows::Win32::{
            Foundation::{POINT, SIZE},
            Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION},
            UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
        };
        let Some(renderer) = self.png.as_ref() else {
            return Ok(());
        };
        let frame = renderer.render(&self.model, &self.settings, content, dpi)?;
        let mut surface = Surface::new(frame.width, frame.height)?;
        surface.copy(&frame.pixels);
        let size = SIZE {
            cx: frame.width,
            cy: frame.height,
        };
        let origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).expect("constant fits"),
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).expect("constant fits"),
        };
        // SAFETY: the owned surface/DC and value pointers remain live until Windows copies the frame.
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&raw const size),
                Some(surface.dc),
                Some(&raw const origin),
                windows::Win32::Foundation::COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
    }
}
use std::os::windows::ffi::OsStrExt;
