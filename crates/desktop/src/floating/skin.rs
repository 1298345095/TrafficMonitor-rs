#![allow(
    unsafe_code,
    reason = "thread-owned Direct2D skin frames and Win32 mask handles"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::{
    display_settings::DisplayContent,
    rendering::hit_mask::{Mask, Region},
    skins::{LegacySkin, SkinSettings},
};
use std::cell::RefCell;
use windows::Win32::Graphics::Gdi::CreateRectRgn;
mod mask;
use mask::MaskImage;

pub(super) struct NativeSkin {
    pub model: LegacySkin,
    pub settings: SkinSettings,
    renderer: crate::skins::direct2d::Renderer,
    clip: RefCell<Option<Region>>,
    last_hit: RefCell<Option<Mask>>,
    mask_large: Option<MaskImage>,
    mask_small: Option<MaskImage>,
}
impl NativeSkin {
    pub fn pixel_size(&self, dpi: u32) -> windows_result::Result<(i32, i32)> {
        crate::skins::direct2d::pixel_size(&self.model, &self.settings, dpi)
    }
    pub fn draw_gpu(
        &self,
        target: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
        generation: u64,
        content: &DisplayContent,
        dpi: u32,
    ) -> windows_result::Result<()> {
        self.renderer.draw_gpu(
            target,
            generation,
            &self.model,
            &self.settings,
            content,
            dpi,
        )
    }
    pub fn load(model: LegacySkin, settings: SkinSettings) -> windows_result::Result<Self> {
        Ok(Self {
            renderer: crate::skins::direct2d::Renderer::new(&model)?,
            clip: RefCell::new(None),
            last_hit: RefCell::new(None),
            mask_large: MaskImage::load(&model.directory.join("background_mask_l.bmp")).ok(),
            mask_small: MaskImage::load(&model.directory.join("background_mask.bmp")).ok(),
            model,
            settings,
        })
    }
    pub fn region(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        dpi: u32,
    ) -> windows_result::Result<()> {
        let (width, height) = self.pixel_size(dpi)?;
        let image = if self.settings.large {
            &self.mask_large
        } else {
            &self.mask_small
        };
        let mask = image
            .as_ref()
            .and_then(|image| image.coverage(width, height).ok());
        let region = if let Some(mask) = mask.filter(|mask| mask.pixels.contains(&1)) {
            mask.region()?
        } else {
            // SAFETY: missing, unreadable, failed or empty BMP masks retain the rectangular
            // legacy fallback. A transparent PNG's separate alpha region may still be empty.
            Region::new(unsafe { CreateRectRgn(0, 0, width, height) })?
        };
        self.install_clip(hwnd, region)
    }
    fn install_clip(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        region: Region,
    ) -> windows_result::Result<()> {
        if self.model.png {
            self.clip.replace(Some(region));
            self.last_hit.replace(None);
            Ok(())
        } else {
            region.install(hwnd)
        }
    }
    pub fn update_hit_region(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        content: &DisplayContent,
        dpi: u32,
    ) -> windows_result::Result<()> {
        use windows::Win32::Graphics::Gdi::{CombineRgn, RGN_AND, RGN_ERROR};
        if !self.model.png {
            return Ok(());
        }
        let mask = self
            .renderer
            .hit_mask(&self.model, &self.settings, content, dpi)?;
        if self.last_hit.borrow().as_ref() == Some(&mask) {
            return Ok(());
        }
        let region = mask.region()?;
        if let Some(clip) = self.clip.borrow().as_ref() {
            // SAFETY: both regions are owned on this UI thread; only destination is modified.
            if unsafe { CombineRgn(Some(region.0), Some(region.0), Some(clip.0), RGN_AND) }
                == RGN_ERROR
            {
                return Err(windows_result::Error::from_thread());
            }
        }
        region.install(hwnd)?;
        self.last_hit.replace(Some(mask));
        Ok(())
    }
}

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
                    |canvas, generation| skin.draw_gpu(canvas.as_interface::<windows::Win32::Graphics::Direct2D::ID2D1DeviceContext>(), generation, content, dpi),
                )
                .unwrap();
        }
        surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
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
