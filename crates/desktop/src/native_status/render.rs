//! One DirectWrite layout supplies both wrapped height and `DirectComposition` glyphs.
use super::Snapshot;
use crate::rendering::{colorref, composition::Surface};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, HWND},
        Graphics::{
            Direct2D::{
                Common::{D2D_RECT_F, D2D1_COLOR_F},
                D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_CLIP,
                D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL,
                DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_WHOLE_WORD,
                DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
                IDWriteTextLayout,
            },
            Gdi::LOGFONTW,
        },
    },
    core::{Error, PCWSTR, Result, w},
};
const BASE_DPI: f32 = 96.0;
const MAX_LAYOUT_HEIGHT_DIP: f32 = 1_000_000.0;
const BOTTOM_ROUNDING_PIXELS: i32 = 1;
pub(super) struct Renderer {
    pub(super) surface: Surface,
    text: Option<Text>,
    factory: Option<IDWriteFactory>,
}
struct Text {
    font: LOGFONTW,
    dpi: u32,
    format: IDWriteTextFormat,
}
impl Renderer {
    pub(super) fn new() -> Self {
        Self {
            surface: Surface::new(),
            text: None,
            factory: None,
        }
    }
    pub(super) fn detach(&mut self) {
        self.surface.detach();
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "native font pixel heights become DirectWrite DIPs"
    )]
    fn format(&mut self, snapshot: &Snapshot) -> Result<&IDWriteTextFormat> {
        let font = &snapshot.font;
        if self
            .text
            .as_ref()
            .is_none_or(|old| old.font != *font || old.dpi != snapshot.dpi)
        {
            if self.factory.is_none() {
                // SAFETY: DirectWrite returns an owned shared factory without COM apartment activation.
                self.factory = Some(unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? });
            }
            let factory = self.factory.as_ref().unwrap();
            let mut size = font.lfHeight.unsigned_abs() as f32;
            // Positive LOGFONT heights denote cell height, negative values denote em height.
            // Only font metadata is bridged; no GDI DC or text measurement is used.
            if font.lfHeight > 0 {
                let mut metrics = DWRITE_FONT_METRICS::default();
                // SAFETY: the copied LOGFONT and initialized font-metrics output remain live.
                unsafe {
                    factory
                        .GetGdiInterop()?
                        .CreateFontFromLOGFONT(font)?
                        .GetMetrics(&raw mut metrics);
                }
                let cell = f32::from(metrics.ascent) + f32::from(metrics.descent);
                if cell == 0.0 {
                    return Err(Error::from_hresult(E_INVALIDARG));
                }
                size *= f32::from(metrics.designUnitsPerEm) / cell;
            }
            size *= BASE_DPI / snapshot.dpi as f32;
            let name: Vec<_> = font
                .lfFaceName
                .iter()
                .copied()
                .take_while(|ch| *ch != 0)
                .chain(Some(0))
                .collect();
            // SAFETY: the factory copies the terminated family name; format is retained by this renderer.
            let format = unsafe {
                let format = factory.CreateTextFormat(
                    PCWSTR(name.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(font.lfWeight.clamp(1, 999)),
                    if font.lfItalic != 0 {
                        DWRITE_FONT_STYLE_ITALIC
                    } else {
                        DWRITE_FONT_STYLE_NORMAL
                    },
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!(""),
                )?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                format
            };
            self.text = Some(Text {
                font: *font,
                dpi: snapshot.dpi,
                format,
            });
        }
        Ok(&self.text.as_ref().unwrap().format)
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded physical label width converts to DIPs"
    )]
    fn layout(&mut self, snapshot: &Snapshot, width: i32) -> Result<IDWriteTextLayout> {
        let format = self.format(snapshot)?.clone();
        let (wide, hotkeys) = text_content(snapshot)?;
        // SAFETY: DirectWrite copies UTF-16 input; decoration ranges refer to that exact input.
        unsafe {
            let layout = self.factory.as_ref().unwrap().CreateTextLayout(
                &wide,
                &format,
                width.max(1) as f32 * BASE_DPI / snapshot.dpi as f32,
                MAX_LAYOUT_HEIGHT_DIP,
            )?;
            let range = DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: u32::try_from(wide.len()).map_err(|_| Error::from_hresult(E_INVALIDARG))?,
            };
            if snapshot.font.lfUnderline != 0 {
                layout.SetUnderline(true, range)?;
            }
            if snapshot.font.lfStrikeOut != 0 {
                layout.SetStrikethrough(true, range)?;
            }
            if snapshot.native_static {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WHOLE_WORD)?;
            }
            for range in hotkeys {
                layout.SetUnderline(true, range)?;
            }
            Ok(layout)
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "round measured DIPs upward into bounded physical control pixels"
    )]
    pub(super) fn measure(&mut self, snapshot: &Snapshot, width: i32) -> Result<i32> {
        if snapshot.text.is_empty() {
            return Ok(0);
        }
        let layout = self.layout(snapshot, width)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: the owned layout writes its measured wrapped-text height to initialized storage.
        unsafe {
            layout.GetMetrics(&raw mut metrics)?;
        }
        Ok(
            (metrics.height * snapshot.dpi as f32 / BASE_DPI).ceil() as i32
                + BOTTOM_ROUNDING_PIXELS,
        )
    }
    /// # Safety
    /// Retain the same-thread owned HWND and frozen snapshot through presentation.
    pub(super) unsafe fn present(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        snapshot: &Snapshot,
        colors: (u32, u32),
    ) -> Result<()> {
        let layout = if snapshot.text.is_empty() {
            None
        } else {
            Some(self.layout(
                snapshot,
                i32::try_from(size.0).map_err(|_| Error::from_hresult(E_INVALIDARG))?,
            )?)
        };
        let background = colorref(colors.0);
        // SAFETY: HWND and immutable scene inputs remain live for the backend's device-loss retry.
        unsafe {
            self.surface
                .render(hwnd, size, snapshot.dpi, 255, |target, _| {
                    target.Clear(Some(&raw const background));
                    target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    if let Some(layout) = &layout {
                        let foreground = colorref(colors.1);
                        let brush = target.CreateSolidColorBrush(&raw const foreground, None)?;
                        // The composition atlas offset can change between frames. Keep
                        // DirectWrite's fractional baseline in label-local coordinates
                        // instead of snapping it against the temporary atlas origin.
                        target.DrawTextLayout(
                            windows_numerics::Vector2::new(0.0, 0.0),
                            layout,
                            &brush,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                        );
                    }
                    Ok(())
                })
        }
    }

    /// # Safety
    /// The owner retains the same-thread parent and frozen label scene through submission.
    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded native rectangles convert to DIPs"
    )]
    pub(super) unsafe fn present_scene(
        &mut self,
        hwnd: HWND,
        scene: &super::canvas::Scene,
    ) -> Result<()> {
        let mut layouts = Vec::with_capacity(scene.rows.len());
        for row in &scene.rows {
            layouts.push(self.layout(&row.snapshot, row.bounds.right - row.bounds.left)?);
        }
        let ratio = BASE_DPI / scene.dpi as f32;
        let transparent = D2D1_COLOR_F::default();
        // SAFETY: every layout and scalar input outlives the backend's synchronous update/retry.
        unsafe {
            self.surface
                .render(hwnd, scene.size, scene.dpi, 255, |target, _| {
                    target.Clear(Some(&raw const transparent));
                    target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    for (row, layout) in scene.rows.iter().zip(&layouts) {
                        let palette = row.palette.unwrap_or(super::adopt::Palette {
                            background: Some(scene.colors.0),
                            text: scene.colors.1,
                        });
                        let foreground_color = colorref(palette.text);
                        let foreground =
                            target.CreateSolidColorBrush(&raw const foreground_color, None)?;
                        let background = if let Some(color) = palette.background {
                            let color = colorref(color);
                            Some(target.CreateSolidColorBrush(&raw const color, None)?)
                        } else {
                            None
                        };
                        let rect = D2D_RECT_F {
                            left: row.bounds.left as f32 * ratio,
                            top: row.bounds.top as f32 * ratio,
                            right: row.bounds.right as f32 * ratio,
                            bottom: row.bounds.bottom as f32 * ratio,
                        };
                        if rect.right <= rect.left || rect.bottom <= rect.top {
                            continue;
                        }
                        let bounds = [row.bounds];
                        let clips = row.clips.as_deref().unwrap_or(&bounds);
                        for clip in clips {
                            let clip = D2D_RECT_F {
                                left: clip.left as f32 * ratio,
                                top: clip.top as f32 * ratio,
                                right: clip.right as f32 * ratio,
                                bottom: clip.bottom as f32 * ratio,
                            };
                            target
                                .PushAxisAlignedClip(&raw const clip, D2D1_ANTIALIAS_MODE_ALIASED);
                            if let Some(background) = &background {
                                target.FillRectangle(&raw const rect, background);
                            }
                            target.DrawTextLayout(
                                windows_numerics::Vector2::new(rect.left, rect.top),
                                layout,
                                &foreground,
                                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                            );
                            target.PopAxisAlignedClip();
                        }
                    }
                    Ok(())
                })
        }
    }
}

fn text_content(snapshot: &Snapshot) -> Result<(Vec<u16>, Vec<DWRITE_TEXT_RANGE>)> {
    let Some(hide_accelerators) = snapshot.prefix else {
        return Ok((snapshot.text.encode_utf16().collect(), Vec::new()));
    };
    let mut text = Vec::new();
    let mut underlines = Vec::new();
    let mut source = snapshot.text.chars();
    while let Some(mut ch) = source.next() {
        let mut underline = false;
        if ch == '&' {
            let Some(next) = source.next() else {
                break;
            };
            ch = next;
            underline = next != '&' && !hide_accelerators;
        }
        let start = u32::try_from(text.len()).map_err(|_| Error::from_hresult(E_INVALIDARG))?;
        let mut units = [0; 2];
        let units = ch.encode_utf16(&mut units);
        text.extend_from_slice(units);
        if underline {
            underlines.push(DWRITE_TEXT_RANGE {
                startPosition: start,
                length: u32::try_from(units.len()).unwrap(),
            });
        }
    }
    Ok((text, underlines))
}
