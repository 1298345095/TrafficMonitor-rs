//! Native display rendering with Direct2D, DirectWrite and system Composition.
//!
//! Native HWND owners pass physical client sizes. Drawing/layout uses DIPs and
//! COLORREF colors (0x00BBGGRR); this adapter applies DPI exactly once. No COM
//! interfaces cross the boundary to the existing windows 0.62 UI bindings.
#![allow(
    unsafe_code,
    reason = "audited Direct2D/DirectWrite/Composition interop boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]

mod image;
mod runtime;
mod text;

use std::{path::Path, rc::Rc};

use windows_canvas::{
    AlphaMode, Bitmap, CanvasCompositionExt, ColorF, DrawingSession, Matrix3x2, Paint, device_lost_error,
    is_device_lost,
};
use windows_composition::{
    CompositionDrawingSurface, CompositionGraphicsDevice, CompositionSurfaceBrush, Compositor,
    DesktopWindowTarget, SpriteVisual, SurfaceStretch,
};
use windows_graphics::{
    Win32::Graphics::Direct2D::{
        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_PRIMITIVE_BLEND_SOURCE_OVER,
        D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1_UNIT_MODE_DIPS, ID2D1Brush, ID2D1DeviceContext,
    },
    core::{Error, HRESULT, Interface},
};

pub use runtime::Runtime;
pub use text::{Font, TextAlign};
pub use windows_canvas::Vector2;

use runtime::{DeviceResources, Shared};

/// A layout rectangle in DIPs, using the native display code's origin/size form.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn native(self) -> windows_canvas::Rect {
        windows_canvas::Rect {
            left: self.x,
            top: self.y,
            right: self.x + self.width,
            bottom: self.y + self.height,
        }
    }
}

fn describe_error(error: Error) -> String {
    format!("{error} (HRESULT {:#010X})", error.code().0 as u32)
}

/// One visual target for one HWND, confined to its owning UI thread. A second
/// surface allows fallible drawing to complete before replacing the visible frame.
pub struct CompositionRenderer {
    // Release the target before its visuals and before the thread's compositor.
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    front: SurfaceBuffer,
    back: SurfaceBuffer,
    width_px: i32,
    height_px: i32,
    hwnd: usize,
    shared: Rc<Shared>,
}

struct SurfaceBuffer {
    brush: CompositionSurfaceBrush,
    surface: CompositionDrawingSurface,
    width_px: i32,
    height_px: i32,
}

impl SurfaceBuffer {
    fn new(
        compositor: &Compositor,
        graphics: &CompositionGraphicsDevice,
        width_px: i32,
        height_px: i32,
    ) -> windows_graphics::core::Result<Self> {
        let surface = graphics.create_drawing_surface(width_px as f32, height_px as f32)?;
        let brush = compositor.create_surface_brush(&surface);
        // The raw HWND visual space and surface are both in physical pixels.
        brush.set_stretch(SurfaceStretch::None);
        Ok(Self {
            brush,
            surface,
            width_px,
            height_px,
        })
    }

    fn resize(&mut self, width_px: i32, height_px: i32) -> windows_graphics::core::Result<()> {
        if (self.width_px, self.height_px) != (width_px, height_px) {
            self.surface.resize(width_px, height_px)?;
            self.width_px = width_px;
            self.height_px = height_px;
        }
        Ok(())
    }
}

impl CompositionRenderer {
    /// Attaches the system compositor to a native display window. The HWND
    /// owner supplies WS_EX_NOREDIRECTIONBITMAP and keeps input policy separate.
    /// The visual remains hidden until its first successful complete draw.
    ///
    /// # Safety
    ///
    /// `hwnd` must be a live HWND owned by the current thread. Drop this renderer
    /// on that thread before destroying or reusing the HWND.
    pub unsafe fn new(hwnd: usize, width_px: i32, height_px: i32) -> Result<Self, String> {
        if hwnd == 0 || width_px < 0 || height_px < 0 {
            return Err("Invalid composition window or size".to_owned());
        }
        let shared = runtime::shared()?;
        let (compositor, graphics) = shared.composition()?;
        let front = SurfaceBuffer::new(&compositor, &graphics, width_px.max(1), height_px.max(1))
            .map_err(describe_error)?;
        let back = SurfaceBuffer::new(&compositor, &graphics, width_px.max(1), height_px.max(1))
            .map_err(describe_error)?;
        let visual = compositor.create_sprite_visual();
        visual.set_size(width_px as f32, height_px as f32);
        visual.set_brush(&front.brush);
        visual.set_visible(false);
        // SAFETY: the caller guarantees ownership and lifetime of this HWND.
        let target = unsafe {
            compositor.create_desktop_window_target_for_hwnd(hwnd as *mut core::ffi::c_void, true)
        }
        .map_err(describe_error)?;
        target.set_root(&visual);
        shared.register(hwnd);
        Ok(Self {
            _target: target,
            visual,
            front,
            back,
            width_px,
            height_px,
            hwnd,
            shared,
        })
    }

    pub fn resize(&mut self, width_px: i32, height_px: i32) -> Result<(), String> {
        if width_px < 0 || height_px < 0 {
            return Err("Invalid composition size".to_owned());
        }
        if (width_px, height_px) == (self.width_px, self.height_px) {
            return Ok(());
        }
        if width_px == 0 || height_px == 0 {
            self.visual.set_visible(false);
        }
        // Resize only the next back buffer in draw(). The currently displayed
        // frame stays valid if allocating or drawing the replacement fails.
        self.width_px = width_px;
        self.height_px = height_px;
        Ok(())
    }

    /// Uniform opacity is applied to the complete composition visual.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.visual.set_opacity(opacity.clamp(0.0, 1.0));
    }

    /// Draws a complete frame. The callback can run twice after device loss and
    /// should only read the already-prepared display snapshot.
    pub fn draw(
        &mut self,
        dpi: u32,
        mut draw: impl FnMut(&mut Frame<'_, '_>) -> Result<(), String>,
    ) -> Result<(), String> {
        if dpi == 0 {
            return Err("Display DPI must be nonzero".to_owned());
        }
        if self.width_px == 0 || self.height_px == 0 {
            return Ok(());
        }
        for attempt in 0..2 {
            if let Err(error) = self.back.resize(self.width_px, self.height_px) {
                if attempt == 0 && is_device_lost(error.code()) {
                    self.shared.recover_device()?;
                    continue;
                }
                return Err(describe_error(error));
            }
            let mut callback_error = None;
            let result = self.back.surface.draw(|session| {
                draw_frame(session, &self.shared, dpi, &mut draw, &mut callback_error)
            });
            match result {
                Ok(true) => {
                    self.visual
                        .set_size(self.width_px as f32, self.height_px as f32);
                    self.visual.set_brush(&self.back.brush);
                    std::mem::swap(&mut self.front, &mut self.back);
                    self.visual.set_visible(true);
                    return Ok(());
                }
                Ok(false) if attempt == 0 => self.shared.recover_device()?,
                Ok(false) => return Err(describe_error(device_lost_error())),
                Err(error) => {
                    return Err(callback_error.unwrap_or_else(|| describe_error(error)));
                }
            }
        }
        unreachable!("the draw retry loop returns after its final attempt")
    }
}

impl Drop for CompositionRenderer {
    fn drop(&mut self) {
        self.shared.unregister(self.hwnd);
    }
}

/// Produces a top-down, tightly packed, premultiplied BGRA frame. Used only at
/// compatibility boundaries such as existing HDC previews and layered-window
/// click-through presentation; ordinary display surfaces stay on the GPU.
pub fn render_offscreen(
    width_px: i32,
    height_px: i32,
    dpi: u32,
    draw: impl FnMut(&mut Frame<'_, '_>) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    let shared = runtime::shared()?;
    render_offscreen_using(&shared, width_px, height_px, dpi, draw)
}

/// Invalidates decoded GPU images when a skin is explicitly reloaded. Existing
/// displayed surfaces retain their pixels while replacement resources are drawn.
pub fn invalidate_bitmap_cache() {
    runtime::invalidate_bitmap_cache();
}

/// Checks the registered D3D device-removal event without waiting. The desktop
/// calls this after message dispatch, including its existing timer ticks, so an
/// unchanged visible frame is also redrawn after a device reset.
pub fn poll_device_loss() -> Result<(), String> {
    runtime::poll_device_loss()
}

fn render_offscreen_using(
    shared: &Shared,
    width_px: i32,
    height_px: i32,
    dpi: u32,
    mut draw: impl FnMut(&mut Frame<'_, '_>) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    if width_px <= 0 || height_px <= 0 || dpi == 0 {
        return Err("Offscreen dimensions and DPI must be positive".to_owned());
    }
    let width = width_px as u32;
    let height = height_px as u32;
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Offscreen bitmap is too large".to_owned())?;
    for attempt in 0..2 {
        let device = shared.resources.borrow().device.clone();
        let mut callback_error = None;
        let result = (|| {
            let target = device.create_render_target(width, height)?;
            target
                .draw(|session| draw_frame(session, shared, dpi, &mut draw, &mut callback_error))?;
            target.read_pixels()
        })();
        match result {
            Ok(pixels) => return Ok(pixels),
            Err(error) if attempt == 0 && is_device_lost(error.code()) => {
                shared.recover_device()?;
            }
            Err(error) => {
                return Err(callback_error.unwrap_or_else(|| describe_error(error)));
            }
        }
    }
    unreachable!("the offscreen retry loop returns after its final attempt")
}

fn draw_frame(
    session: &DrawingSession<'_>,
    shared: &Shared,
    dpi: u32,
    draw: &mut impl FnMut(&mut Frame<'_, '_>) -> Result<(), String>,
    callback_error: &mut Option<String>,
) -> windows_graphics::core::Result<()> {
    let mut resources = shared.resources.borrow_mut();
    let mut frame = Frame::new(session, &mut resources, dpi)?;
    if let Err(message) = draw(&mut frame) {
        *callback_error = Some(message);
        return Err(if frame.device_lost {
            device_lost_error()
        } else {
            Error::from_hresult(HRESULT(0x8000_4005_u32 as i32))
        });
    }
    Ok(())
}

/// A borrowed Direct2D drawing scope. Retaining a context or its atlas offset
/// outside this scope would violate Composition's BeginDraw/EndDraw contract.
pub struct Frame<'frame, 'context> {
    session: &'frame DrawingSession<'context>,
    resources: &'frame mut DeviceResources,
    device_lost: bool,
    _thread: std::marker::PhantomData<Rc<()>>,
}

impl<'frame, 'context> Frame<'frame, 'context> {
    fn new(
        session: &'frame DrawingSession<'context>,
        resources: &'frame mut DeviceResources,
        dpi: u32,
    ) -> windows_graphics::core::Result<Self> {
        let context: &ID2D1DeviceContext = session.as_interface();
        // SAFETY: this interface borrows the live session, using the same
        // windows-core 0.101 ABI. BeginDraw need not reset DPI or drawing state.
        unsafe {
            context.SetDpi(96.0, 96.0);
            context.SetUnitMode(D2D1_UNIT_MODE_DIPS);
            context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        let scale = dpi as f32 / 96.0;
        // DrawingSession appends its BeginDraw atlas offset after this scale;
        // never overwrite the native transform and lose that pixel translation.
        session.set_transform(&Matrix3x2::scale(scale, scale));
        if resources.brush.is_none() {
            resources.brush = Some(session.create_solid_brush(ColorF::WHITE)?);
        }
        Ok(Self {
            session,
            resources,
            device_lost: false,
            _thread: std::marker::PhantomData,
        })
    }

    pub fn clear(&mut self, color: u32, alpha: f32) {
        self.session.clear(colorref(color, alpha));
    }

    pub fn fill_rect(&mut self, rect: Rect, color: u32, alpha: f32) -> Result<(), String> {
        if empty_rect(rect)? {
            return Ok(());
        }
        let brush = self
            .resources
            .brush
            .as_ref()
            .expect("Frame initialized its brush");
        brush.set_color(colorref(color, alpha));
        self.session.fill_rect(&rect.native(), brush);
        Ok(())
    }

    pub fn line(
        &mut self,
        start: Vector2,
        end: Vector2,
        color: u32,
        width: f32,
        dashed: bool,
    ) -> Result<(), String> {
        if ![start.x, start.y, end.x, end.y, width]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err("Invalid line coordinates".to_owned());
        }
        if width <= 0.0 {
            return Ok(());
        }
        let brush = self
            .resources
            .brush
            .as_ref()
            .expect("Frame initialized its brush");
        brush.set_color(colorref(color, 1.0));
        if dashed {
            self.session
                .draw_line_styled(start, end, brush, width, &self.resources.dashed);
        } else {
            self.session.draw_line(start, end, brush, width);
        }
        Ok(())
    }

    /// Text is single-line, vertically centered, clipped to rect, and optionally
    /// trimmed with a character ellipsis. Measuring uses the same DirectWrite
    /// format and includes the width of trailing whitespace.
    pub fn text(
        &mut self,
        font: &Font,
        text: &str,
        rect: Rect,
        alignment: TextAlign,
        ellipsis: bool,
        color: u32,
    ) -> Result<(), String> {
        if text.is_empty() || empty_rect(rect)? {
            return Ok(());
        }
        let layout = font.layout(text, rect.width, rect.height, alignment, ellipsis, true)?;
        let brush = self
            .resources
            .brush
            .as_ref()
            .expect("Frame initialized its brush");
        brush.set_color(colorref(color, 1.0));
        let native_brush: &ID2D1Brush = brush.as_raw_brush().as_interface();
        let context: &ID2D1DeviceContext = self.session.as_interface();
        // SAFETY: both interfaces use windows-core 0.101. The brush belongs to
        // this device; layout and context outlive the call, which retains neither.
        unsafe {
            context.DrawTextLayout(
                Vector2 {
                    x: rect.x,
                    y: rect.y,
                },
                &layout,
                native_brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        Ok(())
    }

    pub fn bitmap(&mut self, path: &Path, rect: Rect, opacity: f32) -> Result<(), String> {
        self.bitmap_with_alpha(path, rect, opacity, AlphaMode::Premultiplied)
    }

    /// Draws legacy BMP colors with embedded source alpha ignored. The supplied
    /// draw opacity still applies to the complete image.
    pub fn bitmap_opaque(&mut self, path: &Path, rect: Rect, opacity: f32) -> Result<(), String> {
        self.bitmap_with_alpha(path, rect, opacity, AlphaMode::Ignore)
    }

    fn bitmap_with_alpha(
        &mut self,
        path: &Path,
        rect: Rect,
        opacity: f32,
        alpha: AlphaMode,
    ) -> Result<(), String> {
        if empty_rect(rect)? {
            return Ok(());
        }
        let bitmap = self.load_bitmap_with_alpha(path, alpha)?;
        self.session
            .draw_bitmap(&bitmap, &rect.native(), opacity.clamp(0.0, 1.0));
        Ok(())
    }

    /// Draws the image's source-pixel rectangle into a destination DIP rectangle.
    /// Images are explicitly uploaded at 96 DPI. Clipping and mapping
    /// the full image retains the existing skin fill/crop behavior.
    pub fn bitmap_region(
        &mut self,
        path: &Path,
        destination: Rect,
        source: Rect,
        opacity: f32,
    ) -> Result<(), String> {
        if empty_rect(destination)? || empty_rect(source)? {
            return Ok(());
        }
        let bitmap = self.load_bitmap(path)?;
        let scale_x = destination.width / source.width;
        let scale_y = destination.height / source.height;
        let full = Rect {
            x: destination.x - source.x * scale_x,
            y: destination.y - source.y * scale_y,
            width: bitmap.width() * scale_x,
            height: bitmap.height() * scale_y,
        };
        self.session.with_clip(&destination.native(), || {
            self.session
                .draw_bitmap(&bitmap, &full.native(), opacity.clamp(0.0, 1.0));
        });
        Ok(())
    }

    fn load_bitmap(&mut self, path: &Path) -> Result<Bitmap, String> {
        self.load_bitmap_with_alpha(path, AlphaMode::Premultiplied)
    }

    fn load_bitmap_with_alpha(&mut self, path: &Path, alpha: AlphaMode) -> Result<Bitmap, String> {
        let cache = match alpha {
            AlphaMode::Premultiplied => &self.resources.bitmaps,
            AlphaMode::Ignore => &self.resources.opaque_bitmaps,
        };
        if let Some(bitmap) = cache.get(path) {
            return Ok(bitmap.clone());
        }
        match image::load_bitmap(self.session, path, alpha) {
            Ok(bitmap) => {
                if self.resources.bitmaps.len() + self.resources.opaque_bitmaps.len() >= 64 {
                    self.resources.bitmaps.clear();
                    self.resources.opaque_bitmaps.clear();
                }
                let cache = match alpha {
                    AlphaMode::Premultiplied => &mut self.resources.bitmaps,
                    AlphaMode::Ignore => &mut self.resources.opaque_bitmaps,
                };
                cache.insert(path.to_owned(), bitmap.clone());
                Ok(bitmap)
            }
            Err(error) => {
                self.device_lost |= is_device_lost(error.code());
                Err(format!(
                    "Could not load {}: {}",
                    path.display(),
                    describe_error(error)
                ))
            }
        }
    }
}

fn colorref(color: u32, alpha: f32) -> ColorF {
    ColorF {
        r: (color & 0xff) as f32 / 255.0,
        g: ((color >> 8) & 0xff) as f32 / 255.0,
        b: ((color >> 16) & 0xff) as f32 / 255.0,
        a: alpha.clamp(0.0, 1.0),
    }
}

fn empty_rect(rect: Rect) -> Result<bool, String> {
    if ![rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err("Invalid drawing rectangle".to_owned());
    }
    Ok(rect.width <= 0.0 || rect.height <= 0.0)
}

#[cfg(test)]
mod tests;
