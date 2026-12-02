use crate::rendering::{colorref, composition::Surface};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, HWND, RECT},
        Graphics::{
            Direct2D::{
                Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL,
                DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
                DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
            },
            Gdi::{COLOR_INFOBK, COLOR_INFOTEXT, COLOR_WINDOWFRAME, GetSysColor, LOGFONTW},
        },
        UI::{
            HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi},
            WindowsAndMessaging::{NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS},
        },
    },
    core::{Error, PCWSTR, Result, w},
};

const BASE_DPI: f32 = 96.0;
const MAX_WIDTH_DIP: f32 = 480.0;
const PADDING_DIP: (f32, f32) = (8.0, 6.0);
const WORK_AREA_INSET_PIXELS: i32 = 8;

#[derive(PartialEq)]
pub(super) struct Snapshot {
    pub(super) text: String,
    pub(super) font: LOGFONTW,
    pub(super) dpi: u32,
    pub(super) work_size: (i32, i32),
    pub(super) colors: [u32; 3],
}
impl Snapshot {
    pub(super) fn read(anchor: HWND, text: String, work: RECT) -> Result<Self> {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: u32::try_from(std::mem::size_of::<NONCLIENTMETRICSW>()).unwrap(),
            ..Default::default()
        };
        // SAFETY: query metadata only, without allocating an HFONT or measuring/drawing via HDC.
        unsafe {
            let dpi = GetDpiForWindow(anchor).max(1);
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                metrics.cbSize,
                Some((&raw mut metrics).cast()),
                0,
                dpi,
            )?;
            Ok(Self {
                text,
                font: metrics.lfStatusFont,
                dpi,
                work_size: (
                    (work.right - work.left - WORK_AREA_INSET_PIXELS).max(1),
                    (work.bottom - work.top - WORK_AREA_INSET_PIXELS).max(1),
                ),
                colors: [
                    GetSysColor(COLOR_INFOBK),
                    GetSysColor(COLOR_INFOTEXT),
                    GetSysColor(COLOR_WINDOWFRAME),
                ],
            })
        }
    }
}

pub(super) struct Renderer {
    pub(super) surface: Surface,
    factory: IDWriteFactory,
}
impl Renderer {
    pub(super) fn new() -> Result<Self> {
        // SAFETY: owned shared DirectWrite factory remains on the creating UI thread.
        let factory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        Ok(Self {
            surface: Surface::new(),
            factory,
        })
    }
    pub(super) fn detach(&mut self) {
        self.surface.detach();
    }
    pub(super) fn is_valid(&self) -> bool {
        self.surface.is_valid()
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "system font pixel metrics convert to bounded DIPs"
    )]
    fn format(&self, snapshot: &Snapshot) -> Result<IDWriteTextFormat> {
        let font = &snapshot.font;
        let mut size = font.lfHeight.unsigned_abs().max(1) as f32;
        // SAFETY: LOGFONT is copied metadata; returned DirectWrite objects are owned.
        unsafe {
            if font.lfHeight > 0 {
                let mut metrics = DWRITE_FONT_METRICS::default();
                self.factory
                    .GetGdiInterop()?
                    .CreateFontFromLOGFONT(font)?
                    .GetMetrics(&raw mut metrics);
                let cell = f32::from(metrics.ascent) + f32::from(metrics.descent);
                if cell == 0.0 {
                    return Err(Error::from_hresult(E_INVALIDARG));
                }
                size *= f32::from(metrics.designUnitsPerEm) / cell;
            }
            let name: Vec<_> = font
                .lfFaceName
                .iter()
                .copied()
                .take_while(|ch| *ch != 0)
                .chain(Some(0))
                .collect();
            let format = self.factory.CreateTextFormat(
                PCWSTR(name.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT(font.lfWeight.clamp(1, 999)),
                if font.lfItalic == 0 {
                    DWRITE_FONT_STYLE_NORMAL
                } else {
                    DWRITE_FONT_STYLE_ITALIC
                },
                DWRITE_FONT_STRETCH_NORMAL,
                size * BASE_DPI / snapshot.dpi as f32,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            Ok(format)
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "round bounded DirectWrite measurements upward to work-area physical pixels"
    )]
    pub(super) fn present(&mut self, hwnd: HWND, snapshot: &Snapshot) -> Result<(i32, i32)> {
        let ratio = BASE_DPI / snapshot.dpi as f32;
        let width = (snapshot.work_size.0 as f32 * ratio).min(MAX_WIDTH_DIP);
        let height = snapshot.work_size.1 as f32 * ratio;
        let pad_x = PADDING_DIP.0.min((width - ratio).max(0.0) / 2.0);
        let pad_y = PADDING_DIP.1.min((height - ratio).max(0.0) / 2.0);
        let wide: Vec<_> = snapshot.text.encode_utf16().collect();
        let format = self.format(snapshot)?;
        // SAFETY: layout copies text and retains its owned format; the HWND lives through submission.
        unsafe {
            let layout = self.factory.CreateTextLayout(
                &wide,
                &format,
                (width - 2.0 * pad_x).max(ratio),
                (height - 2.0 * pad_y).max(ratio),
            )?;
            let range = DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: u32::try_from(wide.len()).unwrap(),
            };
            layout.SetUnderline(snapshot.font.lfUnderline != 0, range)?;
            layout.SetStrikethrough(snapshot.font.lfStrikeOut != 0, range)?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&raw mut metrics)?;
            let size = (
                ((metrics.widthIncludingTrailingWhitespace + 2.0 * pad_x) / ratio).ceil() as i32,
                ((metrics.height + 2.0 * pad_y) / ratio).ceil() as i32,
            );
            let size = (
                size.0.clamp(1, snapshot.work_size.0),
                size.1.clamp(1, snapshot.work_size.1),
            );
            let background = colorref(snapshot.colors[0]);
            let foreground = colorref(snapshot.colors[1]);
            let border = colorref(snapshot.colors[2]);
            self.surface.render(
                hwnd,
                (size.0.cast_unsigned(), size.1.cast_unsigned()),
                snapshot.dpi,
                255,
                |target, _| {
                    target.Clear(Some(&raw const background));
                    target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    let brush = target.CreateSolidColorBrush(&raw const foreground, None)?;
                    target.DrawTextLayout(
                        windows_numerics::Vector2::new(pad_x, pad_y),
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                    );
                    let brush = target.CreateSolidColorBrush(&raw const border, None)?;
                    target.DrawRectangle(
                        &D2D_RECT_F {
                            left: ratio / 2.0,
                            top: ratio / 2.0,
                            right: size.0 as f32 * ratio - ratio / 2.0,
                            bottom: size.1 as f32 * ratio - ratio / 2.0,
                        },
                        &brush,
                        ratio,
                        None,
                    );
                    Ok(())
                },
            )?;
            Ok(size)
        }
    }
}
