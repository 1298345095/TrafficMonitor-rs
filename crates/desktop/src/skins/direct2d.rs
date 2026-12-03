//! WIC-decoded skin backgrounds, rendered with Direct2D and DirectWrite.
#![allow(
    unsafe_code,
    reason = "thread-owned WIC/Direct2D interfaces with synchronous buffers"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{LegacySkin, RenderedSkin, SkinSettings};
use crate::{
    display_settings::DisplayContent,
    rendering::{Apartment, Font, TextEngine, canvas_color, draw_frame, hit_mask::Mask},
};
use std::{cell::RefCell, os::windows::ffi::OsStrExt, path::Path};
use windows::Win32::{
    Foundation::{D2DERR_RECREATE_TARGET, E_INVALIDARG, GENERIC_READ, RECT},
    Graphics::{
        Direct2D::{
            Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
            D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
            D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
            ID2D1Bitmap, ID2D1DeviceContext, ID2D1Factory, ID2D1RenderTarget,
        },
        DirectWrite::{
            DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_TEXT_ALIGNMENT_TRAILING, IDWriteTextLayout,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, GUID_WICPixelFormat32bppPBGRA,
            IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone,
            WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
        },
    },
};
use windows_canvas::{Bitmap, ColorF, DrawingSession, Rect};
use windows_core::{IUnknown, Interface};
use windows_numerics::Vector2;
use windows_result::{Error, Result};
use windows_strings::PCWSTR;
#[cfg(test)]
mod tests;

struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}
pub(super) fn validate_pngs(large: &Path, small: &Path) -> Result<()> {
    let _apartment = Apartment::new()?;
    // The factory and decoded buffers are released before the calling thread's guard.
    let wic: IWICImagingFactory = windows_core::create_instance(&CLSID_WICImagingFactory)?;
    Image::load(&wic, large, true)?;
    Image::load(&wic, small, true)?;
    Ok(())
}
impl Image {
    fn load(wic: &IWICImagingFactory, path: &Path, preserve_alpha: bool) -> Result<Self> {
        Self::decode(wic, path, preserve_alpha).map_err(|error| {
            Error::new(
                error.code(),
                format!("无法读取 {}：{error}", path.display()),
            )
        })
    }
    fn decode(wic: &IWICImagingFactory, path: &Path, preserve_alpha: bool) -> Result<Self> {
        let path_w: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: WIC copies the file into an owned initialized byte buffer before releasing COM inputs.
        unsafe {
            let decoder = wic.CreateDecoderFromFilename(
                PCWSTR(path_w.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                if preserve_alpha {
                    &GUID_WICPixelFormat32bppPBGRA
                } else {
                    &GUID_WICPixelFormat32bppBGR
                },
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let (mut width, mut height) = (0, 0);
            converter.GetSize(&raw mut width, &raw mut height)?;
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                return Err(Error::new(
                    E_INVALIDARG,
                    format!("{} 图片尺寸无效", path.display()),
                ));
            }
            let mut pixels = vec![0; usize::try_from(width * height * 4).expect("bounded image")];
            converter.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
            if !preserve_alpha {
                // BMP backgrounds historically use opaque RGB; their unused alpha byte is not transparency.
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    pixel[3] = 255;
                }
            }
            Ok(Self {
                width,
                height,
                pixels,
            })
        }
    }
}

pub(crate) struct Renderer {
    frame: RefCell<Option<Frame>>,
    hit_background: RefCell<Option<BackgroundCoverage>>,
    gpu: RefCell<Option<GpuImages>>,
    #[cfg(test)]
    uploads: std::cell::Cell<usize>,
    text: RefCell<Option<TextEngine>>,
    images: [Image; 2],
    // COM interfaces above are released before this thread's apartment guard.
    _apartment: Apartment,
}
struct BackgroundCoverage {
    key: (i32, i32, u32, bool),
    mask: Mask,
}
struct GpuImages {
    backgrounds: [Bitmap; 2],
    // Keeping the canonical COM identity alive prevents pointer reuse by a later device.
    device: IUnknown,
    generation: u64,
}
struct Frame {
    backgrounds: [ID2D1Bitmap; 2],
    target: ID2D1RenderTarget,
    bitmap: IWICBitmap,
    size: (i32, i32, u32),
}
impl Renderer {
    pub fn new(model: &LegacySkin) -> Result<Self> {
        let apartment = Apartment::new()?;
        // Decoding needs WIC only until the frozen BGRA images have been copied.
        let images = {
            let wic: IWICImagingFactory = windows_core::create_instance(&CLSID_WICImagingFactory)?;
            [
                Image::load(&wic, &model.background_small, model.png)?,
                Image::load(&wic, &model.background_large, model.png)?,
            ]
        };
        Ok(Self {
            frame: RefCell::new(None),
            hit_background: RefCell::new(None),
            gpu: RefCell::new(None),
            #[cfg(test)]
            uploads: std::cell::Cell::new(0),
            text: RefCell::new(None),
            images,
            _apartment: apartment,
        })
    }
    /// Static background coverage is reused; changing numbers rasterize only their glyph runs.
    pub fn hit_mask(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
    ) -> Result<Mask> {
        let (width, height) = pixel_size(model, settings, dpi)?;
        let key = (width, height, dpi, settings.large);
        if self
            .hit_background
            .borrow()
            .as_ref()
            .is_none_or(|old| old.key != key)
        {
            let image = &self.images[usize::from(settings.large)];
            let rect = background_rect(image, (width, height), model.png);
            self.hit_background.replace(Some(BackgroundCoverage {
                key,
                mask: image.coverage(width, height, rect),
            }));
        }
        let mut mask = self.hit_background.borrow().as_ref().unwrap().mask.clone();
        self.prepare_text(model, settings)?;
        let text = self.text.borrow();
        visit_labels(
            text.as_ref().unwrap(),
            model,
            settings,
            content,
            dpi,
            |layout, rect, _| mask.add_text(&layout, rect, dpi),
        )?;
        Ok(mask)
    }
    /// Draws into an already active composition update, without allocating a CPU frame.
    pub fn draw_gpu(
        &self,
        canvas: &DrawingSession<'_>,
        generation: u64,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
    ) -> Result<()> {
        let (width, height) = pixel_size(model, settings, dpi)?;
        self.prepare_text(model, settings)?;
        // SAFETY: the context belongs to the caller's active update; only owned device/bitmap
        // resources are cached, never the temporary context or its composition target.
        let device: IUnknown = unsafe {
            canvas
                .as_interface::<ID2D1DeviceContext>()
                .GetDevice()?
                .cast()?
        };
        let replace = self
            .gpu
            .borrow()
            .as_ref()
            .is_none_or(|cache| cache.generation != generation || cache.device != device);
        if replace {
            let load =
                |image: &Image| canvas.create_bitmap(&image.pixels, image.width, image.height);
            let backgrounds = [load(&self.images[0])?, load(&self.images[1])?];
            self.gpu.replace(Some(GpuImages {
                backgrounds,
                device,
                generation,
            }));
            #[cfg(test)]
            self.uploads.set(self.uploads.get() + 1);
        }
        let cache = self.gpu.borrow();
        let cache = cache.as_ref().expect("GPU skin backgrounds initialized");
        let text = self.text.borrow();
        let text = text.as_ref().expect("skin text initialized");
        canvas.clear(ColorF::TRANSPARENT);
        canvas.draw_bitmap(
            &cache.backgrounds[usize::from(settings.large)],
            &self.background_bounds((width, height, dpi), settings, model.png),
            1.0,
        );
        visit_labels(
            text,
            model,
            settings,
            content,
            dpi,
            |layout, rect, color| {
                let brush = canvas.create_solid_brush(canvas_color(color))?;
                TextEngine::draw_canvas_layout(
                    canvas,
                    &layout,
                    Vector2::new(rect.left, rect.top),
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
                Ok(())
            },
        )
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "validated font points convert to DIPs"
    )]
    fn prepare_text(&self, model: &LegacySkin, settings: &SkinSettings) -> Result<()> {
        let font = settings.font.as_ref().unwrap_or(&model.font);
        let spec = Font {
            name: font.name.clone(),
            size: font.points as f32 * 96.0 / 72.0,
            bold: font.style & 1 != 0,
            italic: font.style & 2 != 0,
            underline: font.style & 4 != 0,
            strike: font.style & 8 != 0,
        };
        if self
            .text
            .borrow()
            .as_ref()
            .is_none_or(|text| text.font() != &spec)
        {
            self.text.replace(Some(TextEngine::new(spec)?));
        }
        Ok(())
    }
    pub fn render(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
    ) -> Result<RenderedSkin> {
        let result = self.render_once(model, settings, content, dpi);
        if result
            .as_ref()
            .is_err_and(|error| error.code() == D2DERR_RECREATE_TARGET)
        {
            self.render_once(model, settings, content, dpi)
        } else {
            result
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "validated skin geometry and font points convert to DIPs"
    )]
    fn render_once(
        &self,
        model: &LegacySkin,
        settings: &SkinSettings,
        content: &DisplayContent,
        dpi: u32,
    ) -> Result<RenderedSkin> {
        let (width, height) = pixel_size(model, settings, dpi)?;
        let size = (width, height, dpi);
        self.prepare_text(model, settings)?;
        if self
            .frame
            .borrow()
            .as_ref()
            .is_none_or(|frame| frame.size != size)
        {
            self.frame.replace(Some(self.create_frame(size)?));
        }
        let result = {
            let frames = self.frame.borrow();
            let frame = frames.as_ref().expect("frame initialized");
            let text = self.text.borrow();
            let text = text.as_ref().expect("text initialized");
            let draw_result = draw_frame(&frame.target, || {
                self.draw_background(
                    &frame.target,
                    &frame.backgrounds,
                    frame.size,
                    settings,
                    model.png,
                );
                draw_labels(&frame.target, text, model, settings, content, dpi)
            });
            draw_result.and_then(|()| {
                let mut pixels = vec![
                    0;
                    usize::try_from(size.0).expect("positive width")
                        * usize::try_from(size.1).expect("positive height")
                        * 4
                ];
                // SAFETY: EndDraw has completed; the owned WIC bitmap copies into an exact-sized buffer.
                unsafe {
                    frame.bitmap.CopyPixels(
                        std::ptr::null(),
                        u32::try_from(size.0).unwrap() * 4,
                        &mut pixels,
                    )?;
                }
                Ok(RenderedSkin {
                    width: size.0,
                    height: size.1,
                    pixels,
                })
            })
        };
        if result.is_err() {
            self.frame.replace(None);
        }
        result
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded image geometry and DPI become DIPs"
    )]
    fn background_bounds(&self, size: (i32, i32, u32), settings: &SkinSettings, png: bool) -> Rect {
        let ratio = size.2 as f32 / 96.0;
        let image = &self.images[usize::from(settings.large)];
        let geometry = background_rect(image, (size.0, size.1), png);
        Rect {
            left: geometry.left as f32 / ratio,
            top: geometry.top as f32 / ratio,
            right: geometry.right as f32 / ratio,
            bottom: geometry.bottom as f32 / ratio,
        }
    }
    fn draw_background(
        &self,
        target: &ID2D1RenderTarget,
        backgrounds: &[ID2D1Bitmap; 2],
        size: (i32, i32, u32),
        settings: &SkinSettings,
        png: bool,
    ) {
        let bounds = self.background_bounds(size, settings, png);
        // SAFETY: target and cached bitmaps share this frame's lifetime and drawing scope.
        unsafe {
            target.Clear(None);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let rect = D2D_RECT_F {
                left: bounds.left,
                top: bounds.top,
                right: bounds.right,
                bottom: bounds.bottom,
            };
            target.DrawBitmap(
                &backgrounds[usize::from(settings.large)],
                Some(&raw const rect),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded DPI converts to Direct2D's native f32"
    )]
    fn create_frame(&self, size: (i32, i32, u32)) -> Result<Frame> {
        // Only the read-only preview needs a separate software render target. Live drawing
        // uses the composition device through Canvas and never creates these factories.
        let wic: IWICImagingFactory = windows_core::create_instance(&CLSID_WICImagingFactory)?;
        // SAFETY: bitmap dimensions are positive model dimensions; target/bitmap share this owner.
        unsafe {
            let bitmap = wic.CreateBitmap(
                u32::try_from(size.0).unwrap(),
                u32::try_from(size.1).unwrap(),
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?;
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: pixel_format(),
                dpiX: size.2 as f32,
                dpiY: size.2 as f32,
                ..Default::default()
            };
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateWicBitmapRenderTarget(&bitmap, &raw const properties)?;
            let backgrounds = self.create_backgrounds(&target)?;
            Ok(Frame {
                backgrounds,
                target,
                bitmap,
                size,
            })
        }
    }
    fn create_backgrounds(&self, target: &ID2D1RenderTarget) -> Result<[ID2D1Bitmap; 2]> {
        // SAFETY: decoded premultiplied buffers stay live throughout synchronous texture creation.
        unsafe {
            let load = |image: &Image| {
                target.CreateBitmap(
                    D2D_SIZE_U {
                        width: image.width,
                        height: image.height,
                    },
                    Some(image.pixels.as_ptr().cast()),
                    image.width * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: pixel_format(),
                        dpiX: 96.0,
                        dpiY: 96.0,
                    },
                )
            };
            Ok([load(&self.images[0])?, load(&self.images[1])?])
        }
    }
}
pub(crate) fn pixel_size(
    model: &LegacySkin,
    settings: &SkinSettings,
    dpi: u32,
) -> Result<(i32, i32)> {
    if !(48..=960).contains(&dpi) {
        return Err(Error::new(E_INVALIDARG, "DPI 须为48–960"));
    }
    let layout = model.layout(settings.large);
    let scale = |n: i32| {
        n.checked_mul(i32::try_from(dpi).expect("bounded DPI"))
            .map(|pixels| pixels / 96)
    };
    match (scale(layout.width), scale(layout.height)) {
        (Some(width), Some(height)) if width > 0 && height > 0 => Ok((width, height)),
        _ => Err(Error::new(E_INVALIDARG, "皮肤像素尺寸必须为正数且不溢出")),
    }
}
fn pixel_format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "bounded skin text geometry becomes DIPs"
)]
fn draw_labels(
    target: &ID2D1RenderTarget,
    text: &TextEngine,
    model: &LegacySkin,
    settings: &SkinSettings,
    content: &DisplayContent,
    dpi: u32,
) -> Result<()> {
    visit_labels(
        text,
        model,
        settings,
        content,
        dpi,
        |layout, rect, color| TextEngine::draw_layout(target, &layout, rect, color),
    )
}

#[allow(
    clippy::cast_precision_loss,
    reason = "bounded skin text geometry becomes DIPs"
)]
fn visit_labels(
    text: &TextEngine,
    model: &LegacySkin,
    settings: &SkinSettings,
    content: &DisplayContent,
    dpi: u32,
    mut visit: impl FnMut(IDWriteTextLayout, D2D_RECT_F, u32) -> Result<()>,
) -> Result<()> {
    let ratio = dpi as f32 / 96.0;
    let physical_dip = |n: i32| (n * i32::try_from(dpi).unwrap() / 96) as f32 / ratio;
    for mut item in model.text(content, settings) {
        let p = &item.placement;
        let rect = D2D_RECT_F {
            left: physical_dip(p.x),
            top: physical_dip(p.y),
            right: physical_dip(p.x) + physical_dip(p.width),
            bottom: physical_dip(p.y) + physical_dip(model.text_height),
        };
        let mut value = format!("{}{}", item.label, item.value);
        let mut width = text.measure(&value)?.widthIncludingTrailingWhitespace;
        if width > rect.right - rect.left
            && let Some(rounded) = item.rounded_rate_value()
        {
            item.value = rounded;
            value = format!("{}{}", item.label, item.value);
            width = text.measure(&value)?.widthIncludingTrailingWhitespace;
        }
        if p.align == 3 && width < rect.right - rect.left {
            visit(
                text.layout(
                    &item.label,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                rect,
                item.color,
            )?;
            visit(
                text.layout(
                    &item.value,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                )?,
                rect,
                item.color,
            )?;
        } else {
            visit(
                text.layout(
                    &value,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    match p.align {
                        1 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                        2 => DWRITE_TEXT_ALIGNMENT_CENTER,
                        _ => DWRITE_TEXT_ALIGNMENT_LEADING,
                    },
                )?,
                rect,
                item.color,
            )?;
        }
    }
    Ok(())
}

/// Integer center-fill geometry shared by GPU drawing and background input coverage.
fn background_rect(image: &Image, size: (i32, i32), crop: bool) -> RECT {
    let (mut width, mut height) = (i64::from(size.0), i64::from(size.1));
    if crop {
        let (iw, ih) = (i64::from(image.width), i64::from(image.height));
        if iw * height > ih * width {
            width = iw * height / ih;
        } else {
            height = ih * width / iw;
        }
    }
    let left = -(width - i64::from(size.0)) / 2;
    let top = -(height - i64::from(size.1)) / 2;
    RECT {
        left: i32::try_from(left).expect("bounded image geometry"),
        top: i32::try_from(top).expect("bounded image geometry"),
        right: i32::try_from(left + width).expect("bounded image geometry"),
        bottom: i32::try_from(top + height).expect("bounded image geometry"),
    }
}
impl Image {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped bilinear image sampling at physical pixel centers"
    )]
    fn coverage(&self, width: i32, height: i32, rect: RECT) -> Mask {
        let mut mask = Mask::empty(width, height);
        for y in 0..height {
            let sy = ((f64::from(y - rect.top) + 0.5) * f64::from(self.height)
                / f64::from(rect.bottom - rect.top)
                - 0.5)
                .clamp(0.0, f64::from(self.height - 1));
            let (y0, dy) = (sy.floor() as u32, sy.fract());
            let y1 = (y0 + 1).min(self.height - 1);
            for x in 0..width {
                let sx = ((f64::from(x - rect.left) + 0.5) * f64::from(self.width)
                    / f64::from(rect.right - rect.left)
                    - 0.5)
                    .clamp(0.0, f64::from(self.width - 1));
                let (x0, dx) = (sx.floor() as u32, sx.fract());
                let x1 = (x0 + 1).min(self.width - 1);
                let alpha =
                    |px, py| f64::from(self.pixels[((py * self.width + px) * 4 + 3) as usize]);
                let a = (alpha(x0, y0) * (1.0 - dx) + alpha(x1, y0) * dx) * (1.0 - dy)
                    + (alpha(x0, y1) * (1.0 - dx) + alpha(x1, y1) * dx) * dy;
                mask.pixels[(y * width + x) as usize] = u8::from(a > 0.0);
            }
        }
        mask
    }
}
