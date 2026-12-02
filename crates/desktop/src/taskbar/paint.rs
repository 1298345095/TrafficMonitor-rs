//! Shared DirectWrite layout and Direct2D scenes for the live view and offscreen preview.
use super::{Axis, DISPLAY_COLUMNS};
use crate::{
    display_settings::{DisplayContent, MonitorItem},
    rendering::{TextEngine, canvas_color},
    taskbar_appearance::{Colors, GraphHistory, TaskbarLayout},
};
use windows::{
    Win32::{
        Foundation::{RECT, SIZE},
        Graphics::{
            Direct2D::{
                Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_CLIP,
                ID2D1Brush, ID2D1DeviceContext,
            },
            DirectWrite::{
                DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            },
        },
    },
    core::{Interface, Result},
};
use windows_canvas::{ColorF, DrawingSession, Paint, Rect};
use windows_numerics::Vector2;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(super) struct MeasuredLayout {
    pub axis: Axis,
    pub extent: i32,
    pub items: [RECT; DISPLAY_COLUMNS],
    split: [bool; DISPLAY_COLUMNS],
}

pub(super) fn measure_layout(
    engine: &TextEngine,
    dpi: u32,
    content: &DisplayContent,
    axis: Axis,
    cross: i32,
) -> std::result::Result<MeasuredLayout, String> {
    if cross <= 0 {
        return Err("taskbar content thickness is empty".into());
    }
    let mut result = MeasuredLayout {
        axis,
        extent: 0,
        items: [RECT::default(); DISPLAY_COLUMNS],
        split: [false; DISPLAY_COLUMNS],
    };
    let layout = content
        .taskbar_frame()
        .map(|frame| &frame.appearance.layout);
    if axis == Axis::Vertical {
        let default_layout = TaskbarLayout::default();
        let settings = layout.unwrap_or(&default_layout);
        let line = text_size(engine, dpi, "Mg")?.cy
            + 2 * scale(
                i32::from(settings.vertical_margin).abs()
                    + i32::from(settings.offset_top).abs()
                    + 1,
                dpi,
            );
        let gap = scale(i32::from(settings.item_space), dpi);
        let padding = scale(
            2 * (i32::from(settings.item_space) + i32::from(settings.offset_left).abs()),
            dpi,
        );
        if cross <= padding || line <= 0 {
            return Err("taskbar thickness cannot fit the selected text".into());
        }
        for (index, value) in content.items().iter().enumerate() {
            let label = text_size(engine, dpi, &value.label)?.cx;
            let numeric = text_size(engine, dpi, &value.value)?.cx;
            if numeric > cross - padding {
                return Err(
                    "vertical taskbar thickness cannot fit the selected numeric value".into(),
                );
            }
            let split = label + numeric + padding > cross;
            let height = line * if split { 2 } else { 1 };
            result.items[index] = RECT {
                left: 0,
                right: cross,
                top: result.extent,
                bottom: result.extent + height,
            };
            result.split[index] = split;
            result.extent += height;
            if index + 1 < content.items().len() {
                result.extent += gap;
            }
        }
    } else {
        let columns = measure(engine, dpi, content)?;
        result.extent = columns.iter().sum();
        let horizontal = layout.is_some_and(|layout| layout.horizontal);
        for index in 0..content.items().len() {
            let column = if horizontal { index } else { index / 2 };
            let split = layout.is_some()
                && !horizontal
                && index + 1 == content.items().len()
                && index % 2 == 0;
            let rows = if horizontal || content.items().len() == 1 || split {
                1
            } else {
                2
            };
            let row = if horizontal || split {
                0
            } else {
                i32::try_from(index % 2).unwrap_or(0)
            };
            let left = columns[..column].iter().sum::<i32>();
            result.items[index] = RECT {
                left,
                right: left + columns[column],
                top: row * (cross / rows),
                bottom: (row + 1) * (cross / rows),
            };
            result.split[index] = split;
        }
    }
    if result.extent <= 0 {
        return Err("taskbar content extent is empty".into());
    }
    Ok(result)
}
pub(super) fn measure(
    engine: &TextEngine,
    dpi: u32,
    content: &DisplayContent,
) -> std::result::Result<[i32; DISPLAY_COLUMNS], String> {
    let mut columns = [0; DISPLAY_COLUMNS];
    let mut labels = [0; DISPLAY_COLUMNS];
    let mut values = [0; DISPLAY_COLUMNS];
    let layout = content
        .taskbar_frame()
        .map(|frame| &frame.appearance.layout);
    for (index, text) in content.lines().iter().enumerate() {
        let hints = content.taskbar_width_hints_for_row(index);
        let column = if layout.is_some_and(|layout| layout.horizontal) {
            index
        } else {
            index / 2
        };
        if layout.is_some() && content.process_parts(index).is_none() {
            let value = &content.items()[index];
            labels[column] = labels[column].max(text_size(engine, dpi, &value.label)?.cx);
            for text in std::iter::once(value.value.as_str()).chain(
                hints
                    .iter()
                    .map(|hint| hint.strip_prefix(&value.label).unwrap_or(hint)),
            ) {
                values[column] = values[column].max(text_size(engine, dpi, text)?.cx);
            }
            columns[column] = columns[column].max(labels[column] + values[column]);
            continue;
        }
        let numeric = content
            .process_parts(index)
            .map(|(_, rate)| format!("{rate}    "));
        for text in std::iter::once(numeric.as_ref().unwrap_or(text)).chain(hints.iter()) {
            let size = text_size(engine, dpi, text)?;
            columns[column] = columns[column].max(size.cx);
        }
    }
    let padding = layout.map_or_else(
        || i32::try_from(dpi / 6).unwrap_or(16),
        |layout| {
            scale(
                2 * (i32::from(layout.item_space) + i32::from(layout.offset_left).abs()),
                dpi,
            )
        },
    );
    for width in &mut columns {
        if *width > 0 {
            *width += padding;
        }
    }
    Ok(columns)
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "DirectWrite DIP measurements round up to physical taskbar pixels"
)]
fn text_size(engine: &TextEngine, dpi: u32, text: &str) -> std::result::Result<SIZE, String> {
    let metrics = engine
        .measure(text)
        .map_err(|e| super::failure("measure taskbar text", e))?;
    let ratio = dpi as f32 / 96.0;
    Ok(SIZE {
        cx: (metrics.widthIncludingTrailingWhitespace * ratio).ceil() as i32,
        cy: (metrics.height * ratio).ceil() as i32,
    })
}
fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one completed taskbar scene retains the existing cell layout and paint order"
)]
pub(super) fn draw(
    target: &DrawingSession<'_>,
    client: RECT,
    engine: &TextEngine,
    dpi: u32,
    geometry: MeasuredLayout,
    content: &DisplayContent,
    history: &GraphHistory,
    preview: bool,
) -> Result<()> {
    let palette = content
        .taskbar_frame()
        .map_or_else(Colors::default, |frame| {
            frame.appearance.resolved_colors(frame.theme)
        });
    let background = if preview || !palette.is_background_transparent() {
        canvas_color(palette.background)
    } else {
        ColorF::TRANSPARENT
    };
    target.clear(background);
    // SAFETY: this active Canvas session borrows its caller-owned device context. Graph strokes
    // deliberately retain aliased, one-physical-pixel coverage at every taskbar DPI.
    unsafe {
        target
            .as_interface::<ID2D1DeviceContext>()
            .SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
    }
    let layout = content
        .taskbar_frame()
        .map(|frame| &frame.appearance.layout);
    for (index, value) in content.items().iter().enumerate() {
        let horizontal = geometry.axis == Axis::Vertical || layout.is_some_and(|v| v.horizontal);
        let column = if horizontal { index } else { index / 2 };
        let item = geometry.items[index];
        let area = RECT {
            left: client.left + item.left,
            right: client.left + item.right,
            top: client.top + item.top,
            bottom: client.top + item.bottom,
        };
        if let Some(frame) = content.taskbar_frame() {
            let enabled = if matches!(
                value.item,
                MonitorItem::Upload | MonitorItem::Download | MonitorItem::TotalSpeed
            ) {
                frame.appearance.graph.network
            } else {
                frame.appearance.graph.utilization
                    && matches!(
                        value.item,
                        MonitorItem::Cpu
                            | MonitorItem::Memory
                            | MonitorItem::Gpu
                            | MonitorItem::Disk
                    )
            };
            if enabled {
                draw_graph(
                    target,
                    area,
                    dpi,
                    frame.value(value.item),
                    &history.series(value.item),
                    &frame.appearance.graph,
                    palette.graph,
                )?;
            }
        }
        let colors = palette.for_item(value.item);
        if let Some(layout) = layout {
            let label_width = content
                .items()
                .iter()
                .enumerate()
                .filter(|(other, _)| {
                    content.process_parts(*other).is_none()
                        && if horizontal {
                            *other == index
                        } else {
                            *other / 2 == column
                        }
                })
                .filter_map(|(_, item)| text_size(engine, dpi, &item.label).ok())
                .map(|size| size.cx)
                .max()
                .unwrap_or(0);
            draw_value(
                target,
                engine,
                area,
                dpi,
                layout,
                &value.label,
                &value.value,
                colors,
                geometry.split[index],
                content.process_parts(index).is_some(),
                label_width,
            )?;
        } else if geometry.axis == Axis::Vertical || content.process_parts(index).is_some() {
            draw_value(
                target,
                engine,
                area,
                dpi,
                &TaskbarLayout::default(),
                &value.label,
                &value.value,
                colors,
                geometry.split[index],
                content.process_parts(index).is_some(),
                text_size(engine, dpi, &value.label).map_or(0, |size| size.cx),
            )?;
        } else {
            draw_text(
                target,
                engine,
                &content.lines()[index],
                area,
                dpi,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                colors[0],
                false,
            )?;
        }
    }
    Ok(())
}

#[allow(
    clippy::cast_precision_loss,
    reason = "physical taskbar cell coordinates become DIPs"
)]
fn dip(rect: RECT, dpi: u32) -> Rect {
    let ratio = dpi as f32 / 96.0;
    Rect {
        left: rect.left as f32 / ratio,
        top: rect.top as f32 / ratio,
        right: rect.right as f32 / ratio,
        bottom: rect.bottom as f32 / ratio,
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "a single cell's text style and physical clip"
)]
fn draw_text(
    target: &DrawingSession<'_>,
    engine: &TextEngine,
    text: &str,
    bounds: RECT,
    dpi: u32,
    align: DWRITE_TEXT_ALIGNMENT,
    color: u32,
    ellipsis: bool,
) -> Result<()> {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
        return Ok(());
    }
    let rect = dip(bounds, dpi);
    let layout = engine.layout(text, rect.right - rect.left, rect.bottom - rect.top, align)?;
    if ellipsis {
        engine.ellipsize(&layout)?;
    }
    let brush = target.create_solid_brush(canvas_color(color))?;
    TextEngine::draw_canvas_layout(
        target,
        &layout,
        Vector2::new(rect.left, rect.top),
        &brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
    );
    Ok(())
}
#[allow(
    clippy::too_many_arguments,
    reason = "existing label/value cell compatibility settings"
)]
fn draw_value(
    target: &DrawingSession<'_>,
    engine: &TextEngine,
    mut area: RECT,
    dpi: u32,
    layout: &TaskbarLayout,
    label: &str,
    value: &str,
    colors: [u32; 2],
    split: bool,
    ellipsis: bool,
    label_width: i32,
) -> Result<()> {
    let padding = i32::from(layout.item_space);
    let offset = i32::from(layout.offset_left);
    area.left += scale(padding + offset.abs() + offset, dpi);
    area.right -= scale(padding + offset.abs() - offset, dpi);
    area.top += scale(
        i32::from(layout.vertical_margin) + i32::from(layout.offset_top),
        dpi,
    );
    area.bottom += scale(
        -i32::from(layout.vertical_margin) + i32::from(layout.offset_top),
        dpi,
    );
    let mut label_bounds = area;
    let mut value_bounds = area;
    if split {
        label_bounds.bottom = i32::midpoint(area.top, area.bottom);
        value_bounds.top = label_bounds.bottom;
    } else if ellipsis {
        let width = text_size(engine, dpi, value).map_or(0, |size| size.cx);
        value_bounds.left = (area.right - width).max(area.left);
        label_bounds.right = (value_bounds.left - scale(4, dpi)).max(area.left);
    } else {
        label_bounds.right = (area.left + label_width).min(area.right);
        value_bounds.left = label_bounds.right;
    }
    draw_text(
        target,
        engine,
        label,
        label_bounds,
        dpi,
        if split {
            DWRITE_TEXT_ALIGNMENT_CENTER
        } else {
            DWRITE_TEXT_ALIGNMENT_LEADING
        },
        colors[0],
        ellipsis,
    )?;
    draw_text(
        target,
        engine,
        value,
        value_bounds,
        dpi,
        if split {
            DWRITE_TEXT_ALIGNMENT_CENTER
        } else if layout.right_align {
            DWRITE_TEXT_ALIGNMENT_TRAILING
        } else {
            DWRITE_TEXT_ALIGNMENT_LEADING
        },
        colors[1],
        false,
    )
}

#[allow(
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    reason = "graph coordinates retain one-physical-pixel strokes at the target DPI"
)]
fn draw_graph(
    target: &DrawingSession<'_>,
    bounds: RECT,
    dpi: u32,
    current: Option<u16>,
    series: &[Option<u16>],
    settings: &crate::taskbar_appearance::GraphSettings,
    color: u32,
) -> Result<()> {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    if width <= 0 || height <= 0 {
        return Ok(());
    }
    let ratio = dpi as f32 / 96.0;
    let point = |x, y| Vector2::new((x as f32 + 0.5) / ratio, (y as f32 + 0.5) / ratio);
    let brush = target.create_solid_brush(canvas_color(color))?;
    if settings.scrolling {
        let mut last = None;
        for (column, value) in series
            .iter()
            .rev()
            .take(usize::try_from(width).unwrap())
            .enumerate()
        {
            if let Some(value) = value {
                let x = bounds.right - 1 - i32::try_from(column).unwrap();
                let y = bounds.bottom - 1 - (height - 1) * i32::from(*value) / 10_000;
                target.fill_rect(
                    &dip(
                        RECT {
                            left: x,
                            top: y,
                            right: x + 1,
                            bottom: y + 1,
                        },
                        dpi,
                    ),
                    &brush,
                );
                if let Some((px, py)) = last {
                    target.draw_line(point(px, py), point(x, y), &brush, 1.0 / ratio);
                }
                last = Some((x, y));
            } else {
                last = None;
            }
        }
    } else if let Some(value) = current {
        target.fill_rect(
            &dip(
                RECT {
                    right: bounds.left + width * i32::from(value) / 10_000,
                    ..bounds
                },
                dpi,
            ),
            &brush,
        );
    }
    if settings.dashed_box {
        use windows::Win32::Graphics::Direct2D::{
            D2D1_DASH_STYLE_DASH, D2D1_STROKE_STYLE_PROPERTIES,
        };
        // Borrowed Canvas sessions do not create stroke styles from their current factory.
        // Keep this factory's original dash defaults without allocating another GPU device.
        let target = target.as_interface::<ID2D1DeviceContext>();
        let brush = brush.as_raw_brush().as_interface::<ID2D1Brush>();
        // SAFETY: the caller's draw scope retains the context, brush and stroke factory.
        unsafe {
            let style = target.GetFactory()?.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    dashStyle: D2D1_DASH_STYLE_DASH,
                    ..Default::default()
                },
                None,
            )?;
            let from = point(bounds.left, bounds.top);
            let to = point(bounds.right - 1, bounds.bottom - 1);
            target.DrawRectangle(
                &D2D_RECT_F {
                    left: from.x,
                    top: from.y,
                    right: to.x,
                    bottom: to.y,
                },
                brush,
                1.0 / ratio,
                &style,
            );
        }
    }
    Ok(())
}
