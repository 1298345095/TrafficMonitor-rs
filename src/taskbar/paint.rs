//! DirectWrite layout and Direct2D drawing shared by the live taskbar and its preview.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "bounded native pixel geometry is converted to Direct2D DIPs"
)]

use super::Axis;
use crate::{
    display_settings::{DisplayContent, MonitorItem},
    graphics::{Font, Frame, Rect, TextAlign, Vector2},
    taskbar_appearance::{Colors, GraphHistory, TaskbarLayout},
};
use windows::Win32::Foundation::{RECT, SIZE};

pub(super) use super::layout::MeasuredLayout;

pub(super) fn measure_layout(
    font: &Font,
    dpi: u32,
    content: &DisplayContent,
    axis: Axis,
    cross: i32,
) -> Result<MeasuredLayout, String> {
    super::layout::measure_layout(
        &|text| text_size(font, text, dpi),
        dpi,
        content,
        axis,
        cross,
    )
}

fn text_size(font: &Font, text: &str, dpi: u32) -> Result<SIZE, String> {
    let (width, height) = font.measure(text)?;
    let scale = dpi.max(1) as f32 / 96.0;
    let width = (width * scale).ceil();
    let height = (height * scale).ceil();
    if !width.is_finite()
        || !height.is_finite()
        || width < 0.0
        || height < 0.0
        || width >= i32::MAX as f32
        || height >= i32::MAX as f32
    {
        return Err("DirectWrite taskbar text has invalid bounds".into());
    }
    Ok(SIZE {
        cx: width as i32,
        cy: height as i32,
    })
}

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

fn rect(bounds: RECT, dpi: u32) -> Rect {
    let pixel = 96.0 / dpi.max(1) as f32;
    Rect {
        x: bounds.left as f32 * pixel,
        y: bounds.top as f32 * pixel,
        width: (bounds.right - bounds.left).max(0) as f32 * pixel,
        height: (bounds.bottom - bounds.top).max(0) as f32 * pixel,
    }
}

fn point(x: i32, y: i32, dpi: u32) -> Vector2 {
    let pixel = 96.0 / dpi.max(1) as f32;
    Vector2 {
        x: (x as f32 + 0.5) * pixel,
        y: (y as f32 + 0.5) * pixel,
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one completed taskbar observation supplies its geometry, palette, graphs and text"
)]
pub(super) fn draw(
    canvas: &mut Frame<'_, '_>,
    client: RECT,
    font: &Font,
    dpi: u32,
    geometry: MeasuredLayout,
    content: &DisplayContent,
    history: &GraphHistory,
    transparent_background: bool,
) -> Result<(), String> {
    let palette = content
        .taskbar_frame()
        .map_or_else(Colors::default, |frame| {
            frame.appearance.resolved_colors(frame.theme)
        });
    let alpha = if transparent_background && super::transparent_background(content) {
        0.0
    } else {
        1.0
    };
    canvas.clear(palette.background, alpha);
    let layout = content
        .taskbar_frame()
        .map(|frame| &frame.appearance.layout);
    for (index, value) in content.items().iter().enumerate() {
        let horizontal =
            geometry.axis == Axis::Vertical || layout.is_some_and(|layout| layout.horizontal);
        let column = if horizontal { index } else { index / 2 };
        let split = geometry.split[index];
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
                    canvas,
                    area,
                    dpi,
                    frame.value(value.item),
                    &history.series(value.item),
                    frame.appearance.graph.scrolling,
                    frame.appearance.graph.dashed_box,
                    palette.graph,
                )?;
            }
        }
        let colors = palette.for_item(value.item);
        if let Some(layout) = layout {
            let mut label_width = 0;
            for (other, item) in content.items().iter().enumerate() {
                if content.process_parts(other).is_none()
                    && if horizontal {
                        other == index
                    } else {
                        other / 2 == column
                    }
                {
                    label_width = label_width.max(text_size(font, &item.label, dpi)?.cx);
                }
            }
            draw_value(
                canvas,
                font,
                area,
                dpi,
                layout,
                &value.label,
                &value.value,
                colors,
                split,
                content.process_parts(index).is_some(),
                label_width,
            )?;
        } else if geometry.axis == Axis::Vertical || content.process_parts(index).is_some() {
            draw_value(
                canvas,
                font,
                area,
                dpi,
                &TaskbarLayout::default(),
                &value.label,
                &value.value,
                colors,
                split,
                content.process_parts(index).is_some(),
                text_size(font, &value.label, dpi)?.cx,
            )?;
        } else {
            canvas.text(
                font,
                &content.lines()[index],
                rect(area, dpi),
                TextAlign::Center,
                false,
                colors[0],
            )?;
        }
    }
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "one typed label/value cell and its measured text rectangles"
)]
fn draw_value(
    canvas: &mut Frame<'_, '_>,
    font: &Font,
    mut area: RECT,
    dpi: u32,
    layout: &TaskbarLayout,
    label: &str,
    value: &str,
    colors: [u32; 2],
    split: bool,
    ellipsis: bool,
    label_width: i32,
) -> Result<(), String> {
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
        label_bounds.bottom = (area.top + area.bottom) / 2;
        value_bounds.top = label_bounds.bottom;
    } else if ellipsis {
        let width = text_size(font, value, dpi)?.cx;
        value_bounds.left = (area.right - width).max(area.left);
        label_bounds.right = (value_bounds.left - scale(4, dpi)).max(area.left);
    } else {
        label_bounds.right = (area.left + label_width).min(area.right);
        value_bounds.left = label_bounds.right;
    }
    canvas.text(
        font,
        label,
        rect(label_bounds, dpi),
        if split {
            TextAlign::Center
        } else {
            TextAlign::Left
        },
        ellipsis,
        colors[0],
    )?;
    canvas.text(
        font,
        value,
        rect(value_bounds, dpi),
        if split {
            TextAlign::Center
        } else if layout.right_align {
            TextAlign::Right
        } else {
            TextAlign::Left
        },
        false,
        colors[1],
    )
}

#[allow(
    clippy::too_many_arguments,
    reason = "one graph uses its completed observation and the existing graph preferences"
)]
fn draw_graph(
    canvas: &mut Frame<'_, '_>,
    bounds: RECT,
    dpi: u32,
    current: Option<u16>,
    series: &[Option<u16>],
    scrolling: bool,
    dashed: bool,
    color: u32,
) -> Result<(), String> {
    let pixel = 96.0 / dpi.max(1) as f32;
    if scrolling {
        let mut last = None;
        for (column, value) in series
            .iter()
            .rev()
            .take(usize::try_from((bounds.right - bounds.left).max(0)).unwrap_or(0))
            .enumerate()
        {
            if let Some(value) = value {
                let x = bounds.right - 1 - i32::try_from(column).unwrap_or(0);
                let y = bounds.bottom
                    - 1
                    - (bounds.bottom - bounds.top - 1) * i32::from(*value) / 10_000;
                canvas.fill_rect(
                    rect(
                        RECT {
                            left: x,
                            top: y,
                            right: x + 1,
                            bottom: y + 1,
                        },
                        dpi,
                    ),
                    color,
                    1.0,
                )?;
                if let Some((old_x, old_y)) = last {
                    canvas.line(
                        point(old_x, old_y, dpi),
                        point(x, y, dpi),
                        color,
                        pixel,
                        false,
                    )?;
                }
                last = Some((x, y));
            } else {
                last = None;
            }
        }
    } else if let Some(value) = current {
        let bar = RECT {
            right: bounds.left + (bounds.right - bounds.left) * i32::from(value) / 10_000,
            ..bounds
        };
        canvas.fill_rect(rect(bar, dpi), color, 1.0)?;
    }
    if dashed {
        for (from, to) in [
            ((bounds.left, bounds.top), (bounds.right - 1, bounds.top)),
            (
                (bounds.right - 1, bounds.top),
                (bounds.right - 1, bounds.bottom - 1),
            ),
            (
                (bounds.right - 1, bounds.bottom - 1),
                (bounds.left, bounds.bottom - 1),
            ),
            ((bounds.left, bounds.bottom - 1), (bounds.left, bounds.top)),
        ] {
            canvas.line(
                point(from.0, from.1, dpi),
                point(to.0, to.1, dpi),
                color,
                pixel,
                true,
            )?;
        }
    }
    Ok(())
}
