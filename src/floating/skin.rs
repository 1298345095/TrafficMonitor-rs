#![allow(
    unsafe_code,
    reason = "UI-thread-owned BMP handles are selected and restored synchronously"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::{
    display_settings::DisplayContent,
    graphics::{Frame, Rect},
    skins::{LegacySkin, PngRenderer, SkinSettings, SkinTextCache},
};
#[cfg(test)]
use crate::{
    graphics,
    skins::{RenderedSkin, Surface},
};
#[cfg(test)]
use windows::Win32::Graphics::Gdi::HDC;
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
    use windows::Win32::Graphics::Gdi::{
        CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DEFAULT_QUALITY, FF_SWISS, GetPixel,
        OUT_DEFAULT_PRECIS, SetBkMode, TRANSPARENT,
    };

    fn pixels(skin: &NativeSkin, content: &DisplayContent, dpi: u32) -> Vec<u32> {
        let dpi = i32::try_from(dpi).unwrap();
        let layout = skin.model.layout(false);
        let surface = Surface::new(layout.width * dpi / 96, layout.height * dpi / 96).unwrap();
        let f = skin.settings.font.as_ref().unwrap();
        let name: Vec<_> = f.name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: this fixture paints into its own memory DC, restoring the owned font before deletion.
        unsafe {
            let font = CreateFontW(
                -(f.points * dpi + 36) / 72,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                u32::from(FF_SWISS.0),
                PCWSTR(name.as_ptr()),
            );
            assert!(!font.is_invalid());
            let previous = SelectObject(surface.dc, font.into());
            SetBkMode(surface.dc, TRANSPARENT);
            skin.paint(surface.dc, content, u32::try_from(dpi).unwrap());
            SelectObject(surface.dc, previous);
            DeleteObject(font.into()).ok().unwrap();
            (0..surface.height)
                .flat_map(|y| (0..surface.width).map(move |x| GetPixel(surface.dc, x, y).0))
                .collect()
        }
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

    #[test]
    fn bmp_v5_alpha_is_ignored_without_polluting_alpha_bitmap_cache() {
        // Keep one Shared alive so the two policies exercise the same bitmap cache.
        let _graphics = graphics::Runtime::new().expect("create skin graphics");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let directory = std::env::temp_dir()
            .join(format!("tm-bmp-v5-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();

        // A 3x1 BITMAPV5HEADER with straight BGRA, explicit channel masks and sRGB.
        // All pixels contain the same RGB; only alpha changes from 0 to 128 to 255.
        let mut bytes = vec![0_u8; 138];
        bytes[0..2].copy_from_slice(b"BM");
        bytes[2..6].copy_from_slice(&150_u32.to_le_bytes());
        bytes[10..14].copy_from_slice(&138_u32.to_le_bytes());
        bytes[14..18].copy_from_slice(&124_u32.to_le_bytes());
        bytes[18..22].copy_from_slice(&3_i32.to_le_bytes());
        bytes[22..26].copy_from_slice(&1_i32.to_le_bytes());
        bytes[26..28].copy_from_slice(&1_u16.to_le_bytes());
        bytes[28..30].copy_from_slice(&32_u16.to_le_bytes());
        bytes[30..34].copy_from_slice(&3_u32.to_le_bytes()); // BI_BITFIELDS
        bytes[34..38].copy_from_slice(&12_u32.to_le_bytes());
        bytes[54..58].copy_from_slice(&0x00ff_0000_u32.to_le_bytes());
        bytes[58..62].copy_from_slice(&0x0000_ff00_u32.to_le_bytes());
        bytes[62..66].copy_from_slice(&0x0000_00ff_u32.to_le_bytes());
        bytes[66..70].copy_from_slice(&0xff00_0000_u32.to_le_bytes());
        bytes[70..74].copy_from_slice(&0x7352_4742_u32.to_le_bytes()); // LCS_sRGB
        bytes[122..126].copy_from_slice(&4_u32.to_le_bytes()); // LCS_GM_IMAGES
        for alpha in [0, 128, 255] {
            bytes.extend_from_slice(&[31, 103, 211, alpha]);
        }
        for name in ["background.bmp", "background_l.bmp"] {
            std::fs::write(directory.join(name), &bytes).unwrap();
        }
        std::fs::write(
            directory.join("skin.ini"),
            b"[layout]\nwidth_l=3\nheight_l=1\nwidth_s=3\nheight_s=1\n",
        )
        .unwrap();
        let mut model = LegacySkin::read(&directory).unwrap();
        model.small.items.clear();
        model.large.items.clear();
        let path = model.background_small.clone();
        let skin = NativeSkin::load(model, SkinSettings::default()).unwrap();
        let content = DisplayContent::for_render_test(MonitorItem::Download, "");
        let render_alpha = || {
            graphics::render_offscreen(3, 1, 96, |frame| {
                frame.clear(0, 0.0);
                frame.bitmap(
                    &path,
                    Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 3.0,
                        height: 1.0,
                    },
                    1.0,
                )
            })
            .unwrap()
        };
        let alpha = render_alpha();
        assert_eq!(&alpha[..4], &[0, 0, 0, 0]);
        assert_eq!(alpha[7], 128);
        assert_eq!(&alpha[8..12], &[31, 103, 211, 255]);

        let opaque = skin.render(&content, 96).unwrap();
        assert_eq!((opaque.width, opaque.height), (3, 1));
        assert!(
            opaque
                .pixels
                .chunks_exact(4)
                .all(|pixel| pixel == [31, 103, 211, 255]),
            "legacy BMP backgrounds keep source RGB opaque; window regions supply their shape"
        );
        assert_eq!(
            render_alpha(),
            alpha,
            "opaque cache entries must preserve the alpha path"
        );
        drop(skin);
        std::fs::remove_dir_all(directory).unwrap();
    }
}

pub(super) struct NativeSkin {
    pub model: LegacySkin,
    pub settings: SkinSettings,
    png: Option<PngRenderer>,
    text: SkinTextCache,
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
    pub fn load(model: LegacySkin, settings: SkinSettings) -> windows::core::Result<Self> {
        if !model.png {
            // Validate both legacy BMP variants before replacing a live skin.
            let _ = Bitmap::load(&model.background_large)?;
            let _ = Bitmap::load(&model.background_small)?;
        }
        Ok(Self {
            text: SkinTextCache::default(),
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
    /// Draws a skin through the same Direct2D pipeline used by previews.
    pub fn draw(
        &self,
        frame: &mut Frame<'_, '_>,
        content: &DisplayContent,
        dpi: u32,
    ) -> Result<(), String> {
        if let Some(renderer) = self.png.as_ref() {
            return renderer.draw(&self.model, &self.settings, content, dpi, frame);
        }
        let layout = self.model.layout(self.settings.large);
        let path = if self.settings.large {
            &self.model.background_large
        } else {
            &self.model.background_small
        };
        frame.clear(0, 0.0);
        frame.bitmap_opaque(
            path,
            Rect {
                x: 0.0,
                y: 0.0,
                width: layout.width as f32,
                height: layout.height as f32,
            },
            1.0,
        )?;
        self.text.draw(&self.model, &self.settings, content, frame)
    }

    #[cfg(test)]
    pub fn render(
        &self,
        content: &DisplayContent,
        dpi: u32,
    ) -> windows::core::Result<RenderedSkin> {
        if !(48..=960).contains(&dpi) {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_INVALIDARG,
                "DPI 须为48–960",
            ));
        }
        let layout = self.model.layout(self.settings.large);
        let width = layout.width * dpi as i32 / 96;
        let height = layout.height * dpi as i32 / 96;
        let pixels =
            graphics::render_offscreen(width, height, dpi, |frame| self.draw(frame, content, dpi))
                .map_err(crate::skins::native_error)?;
        Ok(RenderedSkin {
            width,
            height,
            pixels,
        })
    }

    #[cfg(test)]
    pub fn paint(&self, dc: HDC, content: &DisplayContent, dpi: u32) {
        use windows::Win32::Graphics::Gdi::BitBlt;
        let image = self.render(content, dpi).expect("render test skin");
        let mut surface = Surface::new(image.width, image.height).expect("test DIB");
        surface.copy(&image.pixels);
        // SAFETY: the caller keeps its test DC live; the owned DIB remains selected during this copy.
        unsafe {
            let _ = BitBlt(
                dc,
                0,
                0,
                image.width,
                image.height,
                Some(surface.dc),
                0,
                0,
                SRCCOPY,
            );
        }
    }
}
use std::os::windows::ffi::OsStrExt;
