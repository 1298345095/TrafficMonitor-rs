//! Direct2D skin drawing shared by live views and read-only previews.
#![allow(
    unsafe_code,
    reason = "the compatibility DIB owns its memory DC and bitmap until the pixel copy completes"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{LegacySkin, SkinFont, SkinSettings, image::Image};
use crate::{
    display_settings::DisplayContent,
    graphics::{self, Font, Frame, Rect, TextAlign},
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
        },
    },
    core::Error,
};

/// A top-down premultiplied BGRA frame for previews and layered-window presentation.
pub struct RenderedSkin {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

pub(crate) struct PngRenderer {
    large: Image,
    small: Image,
    text: SkinTextCache,
    _graphics: graphics::Runtime,
}

impl LegacySkin {
    /// Renders the selected PNG layout without changing resources or creating a window.
    /// # Errors
    /// Returns a missing image, unsupported background, invalid DPI or rendering error.
    pub fn render_png(
        &self,
        content: &DisplayContent,
        settings: &SkinSettings,
        dpi: u32,
    ) -> windows::core::Result<RenderedSkin> {
        PngRenderer::new(self)?.render(self, settings, content, dpi)
    }
}

pub(crate) fn native_error(message: String) -> Error {
    Error::new(E_FAIL, message)
}

impl PngRenderer {
    pub fn new(model: &LegacySkin) -> windows::core::Result<Self> {
        if !model.png {
            return Err(Error::new(E_INVALIDARG, "皮肤未使用 PNG 背景"));
        }
        Ok(Self {
            large: Image::load(&model.background_large)?,
            small: Image::load(&model.background_small)?,
            text: SkinTextCache::default(),
            _graphics: graphics::Runtime::new().map_err(native_error)?,
        })
    }

    pub fn draw(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
        frame: &mut Frame<'_, '_>,
    ) -> Result<(), String> {
        let image = if settings.large {
            &self.large
        } else {
            &self.small
        };
        let path = if settings.large {
            &model.background_large
        } else {
            &model.background_small
        };
        let layout = model.layout(settings.large);
        let scale = dpi as f32 / 96.0;
        let width = layout.width * dpi as i32 / 96;
        let height = layout.height * dpi as i32 / 96;
        let (mut x, mut y, mut image_width, mut image_height) = (0, 0, width, height);
        // Preserve the legacy integer-pixel, aspect-preserving centered FILL calculation.
        if i64::from(image.width) * i64::from(image_height)
            > i64::from(image.height) * i64::from(image_width)
        {
            image_width =
                (i64::from(image.width) * i64::from(image_height) / i64::from(image.height)) as i32;
            x -= (image_width - width) / 2;
        } else {
            image_height =
                (i64::from(image.height) * i64::from(image_width) / i64::from(image.width)) as i32;
            y -= (image_height - height) / 2;
        }
        frame.clear(0, 0.0);
        frame.bitmap(
            path,
            Rect {
                x: x as f32 / scale,
                y: y as f32 / scale,
                width: image_width as f32 / scale,
                height: image_height as f32 / scale,
            },
            1.0,
        )?;
        self.text.draw(model, settings, content, frame)
    }

    pub fn render(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
    ) -> windows::core::Result<RenderedSkin> {
        if !(48..=960).contains(&dpi) {
            return Err(Error::new(E_INVALIDARG, "DPI 须为48–960"));
        }
        let layout = model.layout(settings.large);
        let width = layout.width * dpi as i32 / 96;
        let height = layout.height * dpi as i32 / 96;
        let pixels = graphics::render_offscreen(width, height, dpi, |frame| {
            self.draw(model, settings, content, dpi, frame)
        })
        .map_err(native_error)?;
        Ok(RenderedSkin {
            width,
            height,
            pixels,
        })
    }
}

/// Keeps each skin's font and its bounded text-layout cache across monitoring updates.
#[derive(Default)]
pub(crate) struct SkinTextCache(RefCell<Option<(SkinFont, Font)>>);

impl SkinTextCache {
    pub fn draw(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        frame: &mut Frame<'_, '_>,
    ) -> Result<(), String> {
        let spec = settings.font.as_ref().unwrap_or(&model.font);
        let font = self
            .0
            .borrow()
            .as_ref()
            .filter(|(cached, _)| cached == spec)
            .map(|(_, font)| font.clone());
        let font = match font {
            Some(font) => font,
            None => {
                let font = Font::new(&spec.name, spec.points as f32 * 96.0 / 72.0, spec.style)?;
                self.0.replace(Some((spec.clone(), font.clone())));
                font
            }
        };
        draw_text(model, settings, content, &font, frame)
    }
}

/// Uses the same DirectWrite layout policy for PNG, BMP, preview and live content.
fn draw_text(
    model: &LegacySkin,
    settings: &SkinSettings,
    content: &DisplayContent,
    font: &Font,
    frame: &mut Frame<'_, '_>,
) -> Result<(), String> {
    for mut item in model.text(content, settings) {
        let p = &item.placement;
        let bounds = Rect {
            x: p.x as f32,
            y: p.y as f32,
            width: p.width as f32,
            height: model.text_height as f32,
        };
        let mut text = format!("{}{}", item.label, item.value);
        let mut width = font.measure(&text)?.0;
        if width > bounds.width
            && let Some(value) = item.rounded_rate_value()
        {
            item.value = value;
            text = format!("{}{}", item.label, item.value);
            width = font.measure(&text)?.0;
        }
        if p.align == 3 && width < bounds.width {
            frame.text(
                font,
                &item.label,
                bounds,
                TextAlign::Left,
                false,
                item.color,
            )?;
            frame.text(
                font,
                &item.value,
                bounds,
                TextAlign::Right,
                false,
                item.color,
            )?;
        } else {
            let align = match p.align {
                1 => TextAlign::Right,
                2 => TextAlign::Center,
                _ => TextAlign::Left,
            };
            frame.text(font, &text, bounds, align, false, item.color)?;
        }
    }
    Ok(())
}

pub(crate) struct Surface {
    pub dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    pub width: i32,
    pub height: i32,
}
impl Surface {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        if width <= 0 || height <= 0 {
            return Err(Error::new(E_INVALIDARG, "图片尺寸必须为正数"));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>())
                    .expect("header fits"),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: positive model-bounded dimensions, writable header and output pointer; handles owned below.
        unsafe {
            let bitmap = CreateDIBSection(
                None,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                let _ = DeleteObject(bitmap.into());
                return Err(Error::from_thread());
            }
            let previous = SelectObject(dc, bitmap.into());
            let result = Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                width,
                height,
            };
            std::ptr::write_bytes(result.bits, 0, result.len());
            std::result::Result::Ok(result)
        }
    }
    fn len(&self) -> usize {
        usize::try_from(self.width).expect("positive width")
            * usize::try_from(self.height).expect("positive height")
            * 4
    }
    pub fn copy(&mut self, pixels: &[u8]) {
        assert_eq!(pixels.len(), self.len());
        // SAFETY: the exclusive frame's initialized DIB has exactly this many bytes, no Rust references alias it.
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.bits, self.len());
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: all pixel copies are complete; restore before deleting the owned bitmap/DC.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        display_settings::{DisplaySettings, MonitorItem},
        skins::SkinFont,
    };
    use std::path::Path;

    #[test]
    fn rounding_fallback_preserves_units_labels_and_other_metrics() {
        let model = LegacySkin::read(Path::new("tests/fixtures/skins/png_default")).unwrap();
        let content = DisplaySettings::default().content_for_items(None, &[MonitorItem::Download]);
        let mut text = model.text(&content, &SkinSettings::default()).remove(1);
        let label = text.label.clone();
        for (value, rounded) in [
            ("104.1 KiB/s", "104 KiB/s"),
            ("104.5 MiB/s", "105 MiB/s"),
            ("999.9 Gbit/s", "1000 Gbit/s"),
            ("0.1 B/s", "0 B/s"),
        ] {
            text.value = value.into();
            assert_eq!(text.rounded_rate_value().as_deref(), Some(rounded));
            assert_eq!(text.value, value);
            assert_eq!(text.label, label);
        }
        for status in ["采样中", "不可用", "采样中断", "104 KiB/s", "—"] {
            text.value = status.into();
            assert_eq!(text.rounded_rate_value(), None);
        }
        for item in [
            MonitorItem::Cpu,
            MonitorItem::CpuFrequency,
            MonitorItem::Memory,
            MonitorItem::TodayTraffic,
        ] {
            text.placement.item = Some(item);
            text.value = "104.1 KiB/s".into();
            assert_eq!(text.rounded_rate_value(), None);
        }
    }

    #[test]
    fn png_rate_precision_depends_on_the_measured_width_with_the_rendered_font_and_dpi() {
        let mut model = LegacySkin::read(Path::new("tests/fixtures/skins/png_default")).unwrap();
        model
            .small
            .items
            .retain(|p| p.item == Some(MonitorItem::Download));
        model.small.items[0].x = 4;
        let renderer = PngRenderer::new(&model).unwrap();
        let settings = SkinSettings {
            font: Some(SkinFont {
                name: "Consolas".into(),
                points: 10,
                style: 0,
            }),
            labels: Some([String::new(), "RX ".into(), String::new(), String::new()]),
            ..Default::default()
        };
        let precise = DisplayContent::for_render_test(MonitorItem::Download, "104.1 KiB/s");
        let integer = DisplayContent::for_render_test(MonitorItem::Download, "104 KiB/s");
        for dpi in [96, 144, 192] {
            for align in 0..=3 {
                model.small.items[0].align = align;
                model.small.items[0].width = 98;
                let narrow = renderer.render(&model, &settings, &precise, dpi).unwrap();
                let expected = renderer.render(&model, &settings, &integer, dpi).unwrap();
                assert!(
                    narrow.pixels == expected.pixels,
                    "overflow must render the complete integer rate: dpi={dpi}, align={align}"
                );
                model.small.items[0].width = 200;
                let wide = renderer.render(&model, &settings, &precise, dpi).unwrap();
                let rounded = renderer.render(&model, &settings, &integer, dpi).unwrap();
                assert!(
                    wide.pixels != rounded.pixels,
                    "a fitting rate must retain its decimal: dpi={dpi}, align={align}"
                );
            }
        }
        assert_eq!(precise.items()[0].value, "104.1 KiB/s");
    }
}
