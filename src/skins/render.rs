//! The native PNG frame is shared by the floating view and read-only skin previews.
#![allow(
    unsafe_code,
    reason = "GDI/GDI+ surfaces and objects remain owned for each synchronous render"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{
    LegacySkin, SkinSettings,
    image::{Image, check},
};
use crate::display_settings::DisplayContent;
use windows::{
    Win32::{
        Foundation::E_INVALIDARG,
        Graphics::{
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
                CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DEFAULT_QUALITY, DIB_RGB_COLORS,
                DeleteDC, DeleteObject, FF_SWISS, HBITMAP, HDC, HGDIOBJ, OUT_DEFAULT_PRECIS,
                SelectObject,
            },
            GdiPlus::{
                FlushIntentionSync, GdipCreateFontFromDC, GdipCreateFromHDC, GdipCreateSolidFill,
                GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteGraphics,
                GdipDeleteStringFormat, GdipDrawImageRectI, GdipDrawString, GdipFlush,
                GdipMeasureString, GdipSetInterpolationMode, GdipSetStringFormatAlign,
                GdipSetStringFormatFlags, GdipSetStringFormatLineAlign,
                GdipSetStringFormatTrimming, GpFont, GpGraphics, GpSolidFill, GpStringFormat,
                InterpolationModeHighQuality, RectF, StringAlignment, StringAlignmentCenter,
                StringAlignmentFar, StringAlignmentNear, StringFormatFlagsNoFitBlackBox,
                StringFormatFlagsNoWrap, StringTrimmingNone,
            },
        },
    },
    core::{Error, PCWSTR},
};

/// A top-down premultiplied BGRA frame suitable for `UpdateLayeredWindow`.
pub struct RenderedSkin {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}
pub(crate) struct PngRenderer {
    large: Image,
    small: Image,
}
impl LegacySkin {
    /// Renders the selected PNG layout without changing resources or creating a window.
    /// # Errors
    /// Returns a missing image, unsupported background, invalid DPI or native rendering error.
    pub fn render_png(
        &self,
        content: &DisplayContent,
        settings: &SkinSettings,
        dpi: u32,
    ) -> windows::core::Result<RenderedSkin> {
        if !self.png {
            return Err(Error::new(E_INVALIDARG, "皮肤未使用 PNG 背景"));
        }
        super::direct2d::Renderer::new(self)?.render(self, settings, content, dpi)
    }
}
impl PngRenderer {
    pub fn new(model: &LegacySkin) -> windows::core::Result<Self> {
        if !model.png {
            return Err(Error::new(E_INVALIDARG, "皮肤未使用 PNG 背景"));
        }
        std::result::Result::Ok(Self {
            large: Image::load(&model.background_large)?,
            small: Image::load(&model.background_small)?,
        })
    }
    #[allow(
        clippy::too_many_lines,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "one native frame uses GDI+ REAL rectangles with bounded pixel coordinates and original rounded text width"
    )]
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
        let dpi = i32::try_from(dpi).expect("bounded DPI");
        let scale = |n: i32| n * dpi / 96;
        let layout = model.layout(settings.large);
        let surface = Surface::new(scale(layout.width), scale(layout.height))?;
        let image = if settings.large {
            &self.large
        } else {
            &self.small
        };
        // SAFETY: all objects wrap live surface-owned memory; every returned object has a Drop.
        unsafe {
            let mut graphics = std::ptr::null_mut();
            check(GdipCreateFromHDC(surface.dc, &raw mut graphics))?;
            let graphics = Graphics(graphics);
            check(GdipSetInterpolationMode(
                graphics.0,
                InterpolationModeHighQuality,
            ))?;
            let (mut image_x, mut image_y, mut image_width, mut image_height) =
                (0, 0, surface.width, surface.height);
            // Original ImageDrawAreaConvert(FILL): aspect-preserving center crop, integer math.
            if image.width * image_height > image.height * image_width {
                image_width = image.width * image_height / image.height;
                image_x -= (image_width - surface.width) / 2;
            } else {
                image_height = image.height * image_width / image.width;
                image_y -= (image_height - surface.height) / 2;
            }
            check(GdipDrawImageRectI(
                graphics.0,
                image.handle,
                image_x,
                image_y,
                image_width,
                image_height,
            ))?;
            check(GdipFlush(graphics.0, FlushIntentionSync))?;
            let alpha_before = surface
                .bytes()
                .chunks_exact(4)
                .map(|p| p[3])
                .collect::<Vec<_>>();
            let f = settings.font.as_ref().unwrap_or(&model.font);
            let name: Vec<_> = f.name.encode_utf16().chain(Some(0)).collect();
            let hfont = CreateFontW(
                -(f.points * dpi + 36) / 72,
                0,
                0,
                0,
                if f.style & 1 != 0 { 700 } else { 400 },
                u32::from(f.style & 2 != 0),
                u32::from(f.style & 4 != 0),
                u32::from(f.style & 8 != 0),
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                u32::from(FF_SWISS.0),
                PCWSTR(name.as_ptr()),
            );
            if hfont.is_invalid() {
                return Err(Error::from_thread());
            }
            let previous = SelectObject(surface.dc, hfont.into());
            let mut font = std::ptr::null_mut();
            let font_result = check(GdipCreateFontFromDC(surface.dc, &raw mut font));
            SelectObject(surface.dc, previous);
            let _ = DeleteObject(hfont.into());
            font_result?;
            let font = Font(font);
            let mut format = std::ptr::null_mut();
            check(GdipCreateStringFormat(0, 0, &raw mut format))?;
            let format = Format(format);
            check(GdipSetStringFormatLineAlign(
                format.0,
                StringAlignmentCenter,
            ))?;
            check(GdipSetStringFormatFlags(
                format.0,
                StringFormatFlagsNoFitBlackBox.0 | StringFormatFlagsNoWrap.0,
            ))?;
            check(GdipSetStringFormatTrimming(format.0, StringTrimmingNone))?;
            for mut item in model.text(content, settings) {
                let p = &item.placement;
                let rect = RectF {
                    X: scale(p.x) as f32,
                    Y: scale(p.y) as f32,
                    Width: scale(p.width) as f32,
                    Height: scale(model.text_height) as f32,
                };
                let color = 0xff00_0000
                    | ((item.color & 255) << 16)
                    | (item.color & 0xff00)
                    | ((item.color >> 16) & 255);
                let mut brush = std::ptr::null_mut();
                check(GdipCreateSolidFill(color, &raw mut brush))?;
                let brush = Brush(brush);
                let mut text = format!("{}{}", item.label, item.value);
                let mut width = measure_width(graphics.0, font.0, &text)?;
                if width > rect.Width
                    && let Some(value) = item.rounded_rate_value()
                {
                    item.value = value;
                    text = format!("{}{}", item.label, item.value);
                    width = measure_width(graphics.0, font.0, &text)?;
                }
                if p.align == 3 && ((width + 0.5) as i32) < scale(p.width) {
                    draw(
                        graphics.0,
                        font.0,
                        format.0,
                        brush.0,
                        &item.label,
                        &rect,
                        StringAlignmentNear,
                    )?;
                    draw(
                        graphics.0,
                        font.0,
                        format.0,
                        brush.0,
                        &item.value,
                        &rect,
                        StringAlignmentFar,
                    )?;
                } else {
                    draw(
                        graphics.0,
                        font.0,
                        format.0,
                        brush.0,
                        &text,
                        &rect,
                        match p.align {
                            1 => StringAlignmentFar,
                            2 => StringAlignmentCenter,
                            _ => StringAlignmentNear,
                        },
                    )?;
                }
            }
            check(GdipFlush(graphics.0, FlushIntentionSync))?;
            let mut pixels = surface.bytes().to_vec();
            // Original FixBitmapTextAlpha repairs only GDI text's cleared alpha over opaque pixels.
            for (p, &before) in pixels.chunks_exact_mut(4).zip(&alpha_before) {
                if p[3] == 0 && before != 0 {
                    p[3] = 255;
                }
            }
            std::result::Result::Ok(RenderedSkin {
                width: surface.width,
                height: surface.height,
                pixels,
            })
        }
    }
}
unsafe fn measure_width(
    graphics: *mut GpGraphics,
    font: *mut GpFont,
    text: &str,
) -> windows::core::Result<f32> {
    let wide: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    let mut measured = RectF::default();
    let origin = RectF::default();
    // SAFETY: caller retains the frame-owned graphics/font; text and output live through the call.
    unsafe {
        check(GdipMeasureString(
            graphics,
            PCWSTR(wide.as_ptr()),
            -1,
            font,
            &raw const origin,
            std::ptr::null(),
            &raw mut measured,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ))?;
    }
    Ok(measured.Width)
}
unsafe fn draw(
    graphics: *mut GpGraphics,
    font: *mut GpFont,
    format: *mut GpStringFormat,
    brush: *mut GpSolidFill,
    text: &str,
    rect: &RectF,
    align: StringAlignment,
) -> windows::core::Result<()> {
    let text: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: all pointers are frame-owned GDI+ objects and text lives through synchronous drawing.
    unsafe {
        check(GdipSetStringFormatAlign(format, align))?;
        check(GdipDrawString(
            graphics,
            PCWSTR(text.as_ptr()),
            -1,
            font,
            rect,
            format,
            brush.cast(),
        ))
    }
}
struct Graphics(*mut GpGraphics);
impl Drop for Graphics {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns the graphics from GdipCreateFromHDC; it is dropped before
        // the frame's surface/DC and the renderer images' GDI+ runtimes leave scope.
        unsafe {
            GdipDeleteGraphics(self.0);
        }
    }
}
struct Font(*mut GpFont);
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: GdipCreateFontFromDC returned this exclusively owned font. All synchronous
        // measurement/drawing has finished, and the renderer keeps GDI+ initialized through Drop.
        unsafe {
            GdipDeleteFont(self.0);
        }
    }
}
struct Format(*mut GpStringFormat);
impl Drop for Format {
    fn drop(&mut self) {
        // SAFETY: this format was allocated by GdipCreateStringFormat, is no longer borrowed by
        // synchronous drawing, and is disposed while the renderer's GDI+ runtimes remain live.
        unsafe {
            GdipDeleteStringFormat(self.0);
        }
    }
}
struct Brush(*mut GpSolidFill);
impl Drop for Brush {
    fn drop(&mut self) {
        // SAFETY: this exclusively owned solid brush is used only by completed synchronous
        // draw calls and is deleted before its renderer images' GDI+ runtimes are shut down.
        unsafe {
            GdipDeleteBrush(self.0.cast());
        }
    }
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
    fn bytes(&self) -> &[u8] {
        // SAFETY: the DIB's initialized 32-bit top-down allocation outlives the returned borrow.
        unsafe { std::slice::from_raw_parts(self.bits, self.len()) }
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
        // SAFETY: GDI+ graphics have already been dropped; restore before deleting the owned bitmap/DC.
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
