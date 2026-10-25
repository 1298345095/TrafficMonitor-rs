//! Shared native taskbar/preview renderer. Painting only reads completed graph observations.
#![allow(
    unsafe_code,
    reason = "UI-owned GDI handles and synchronous initialized buffers"
)]
use super::{Axis, DISPLAY_COLUMNS};
use crate::{
    display_settings::{DisplayContent, MonitorItem},
    taskbar_appearance::{Colors, GraphHistory, TaskbarLayout},
};

#[derive(Clone, Copy)]
pub(super) struct MeasuredLayout {
    pub axis: Axis,
    pub extent: i32,
    pub items: [RECT; DISPLAY_COLUMNS],
    split: [bool; DISPLAY_COLUMNS],
}

pub(super) fn measure_layout(
    dc: HDC,
    dpi: u32,
    content: &DisplayContent,
    axis: Axis,
    cross: i32,
) -> Result<MeasuredLayout, String> {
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
        let line = text_size(dc, "Mg")?.cy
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
            let label = text_size(dc, &value.label)?.cx;
            let numeric = text_size(dc, &value.value)?.cx;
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
        let columns = measure(dc, dpi, content)?;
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
use windows::Win32::{
    Foundation::{COLORREF, RECT, SIZE},
    Graphics::Gdi::{
        CreatePen, CreateSolidBrush, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
        DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect,
        GetTextExtentPoint32W, HDC, HFONT, LineTo, MoveToEx, PS_DASH, PS_SOLID, SelectObject,
        SetBkMode, SetPixelV, SetTextColor, TRANSPARENT,
    },
};

pub(super) fn measure(
    dc: HDC,
    dpi: u32,
    content: &DisplayContent,
) -> Result<[i32; DISPLAY_COLUMNS], String> {
    let mut columns = [0; DISPLAY_COLUMNS];
    let mut labels = [0; DISPLAY_COLUMNS];
    let mut values = [0; DISPLAY_COLUMNS];
    let layout = content
        .taskbar_frame()
        .map(|frame| &frame.appearance.layout);
    for (index, (text, hint)) in content
        .lines()
        .iter()
        .zip(content.width_hints())
        .enumerate()
    {
        let column = if layout.is_some_and(|layout| layout.horizontal) {
            index
        } else {
            index / 2
        };
        if layout.is_some() && content.process_parts(index).is_none() {
            let value = &content.items()[index];
            labels[column] = labels[column].max(text_size(dc, &value.label)?.cx);
            for text in [
                value.value.as_str(),
                hint.strip_prefix(&value.label).unwrap_or(hint),
            ] {
                values[column] = values[column].max(text_size(dc, text)?.cx);
            }
            columns[column] = columns[column].max(labels[column] + values[column]);
            continue;
        }
        let numeric = content
            .process_parts(index)
            .map(|(_, rate)| format!("{rate}    "));
        for text in [numeric.as_ref().unwrap_or(text), hint] {
            let size = text_size(dc, text)?;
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
fn text_size(dc: HDC, text: &str) -> Result<SIZE, String> {
    let mut size = SIZE::default();
    // SAFETY: the GDI DC is caller-owned and the UTF-16 buffer/output are live for this call.
    if unsafe { GetTextExtentPoint32W(dc, &text.encode_utf16().collect::<Vec<_>>(), &raw mut size) }
        .as_bool()
    {
        Ok(size)
    } else {
        Err("measure taskbar content failed".into())
    }
}
fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

#[allow(
    clippy::too_many_lines,
    reason = "one frame keeps GDI font selection, background, ordered graphs/text and restoration together"
)]
pub(super) fn draw(
    dc: HDC,
    client: RECT,
    font: HFONT,
    dpi: u32,
    geometry: MeasuredLayout,
    content: &DisplayContent,
    history: &GraphHistory,
) -> Result<(), String> {
    let palette = content
        .taskbar_frame()
        .map_or_else(Colors::default, |frame| {
            frame.appearance.resolved_colors(frame.theme)
        });
    // SAFETY: each temporary brush/font selection is released or restored before returning.
    unsafe {
        let background = CreateSolidBrush(COLORREF(palette.background));
        if background.is_invalid() {
            return Err("create taskbar background brush failed".into());
        }
        FillRect(dc, &raw const client, background);
        let _ = DeleteObject(background.into());
        SetBkMode(dc, TRANSPARENT);
        let previous = SelectObject(dc, font.into());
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
                        dc,
                        area,
                        frame.value(value.item),
                        &history.series(value.item),
                        frame.appearance.graph.scrolling,
                        frame.appearance.graph.dashed_box,
                        palette.graph,
                    );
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
                    .filter_map(|(_, item)| text_size(dc, &item.label).ok())
                    .map(|size| size.cx)
                    .max()
                    .unwrap_or(0);
                draw_value(
                    dc,
                    area,
                    dpi,
                    layout,
                    &value.label,
                    &value.value,
                    colors,
                    split,
                    content.process_parts(index).is_some(),
                    label_width,
                );
            } else if geometry.axis == Axis::Vertical || content.process_parts(index).is_some() {
                draw_value(
                    dc,
                    area,
                    dpi,
                    &TaskbarLayout::default(),
                    &value.label,
                    &value.value,
                    colors,
                    split,
                    content.process_parts(index).is_some(),
                    text_size(dc, &value.label).map_or(0, |size| size.cx),
                );
            } else {
                SetTextColor(dc, COLORREF(colors[0]));
                draw_text(dc, &content.lines()[index], area, DT_CENTER);
            }
        }
        SelectObject(dc, previous);
    }
    Ok(())
}
fn draw_text(dc: HDC, text: &str, mut bounds: RECT, alignment: DRAW_TEXT_FORMAT) {
    // SAFETY: caller owns this DC and synchronous DrawText reads the live initialized text/RECT.
    unsafe {
        DrawTextW(
            dc,
            &mut text.encode_utf16().collect::<Vec<_>>(),
            &raw mut bounds,
            alignment | DT_VCENTER | DT_SINGLELINE,
        );
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "one typed label/value cell and its concrete native layout"
)]
fn draw_value(
    dc: HDC,
    mut area: RECT,
    dpi: u32,
    layout: &TaskbarLayout,
    label: &str,
    value: &str,
    colors: [u32; 2],
    split: bool,
    ellipsis: bool,
    label_width: i32,
) {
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
        let width = text_size(dc, value).map_or(0, |size| size.cx);
        value_bounds.left = (area.right - width).max(area.left);
        label_bounds.right = (value_bounds.left - scale(4, dpi)).max(area.left);
    } else {
        label_bounds.right = (area.left + label_width).min(area.right);
        value_bounds.left = label_bounds.right;
    }
    // SAFETY: this caller-owned DC and color values contain no borrowed native resources.
    unsafe {
        SetTextColor(dc, COLORREF(colors[0]));
    }
    draw_text(
        dc,
        label,
        label_bounds,
        if split {
            if ellipsis {
                DT_CENTER | DT_END_ELLIPSIS
            } else {
                DT_CENTER
            }
        } else if ellipsis {
            DT_LEFT | DT_END_ELLIPSIS
        } else {
            DT_LEFT
        },
    );
    unsafe {
        SetTextColor(dc, COLORREF(colors[1]));
    }
    draw_text(
        dc,
        value,
        value_bounds,
        if split {
            DT_CENTER
        } else if layout.right_align {
            DT_RIGHT
        } else {
            DT_LEFT
        },
    );
}
fn draw_graph(
    dc: HDC,
    bounds: RECT,
    current: Option<u16>,
    series: &[Option<u16>],
    scrolling: bool,
    dashed: bool,
    color: u32,
) {
    // SAFETY: all GDI objects are local, all selections are restored, and every coordinate is numeric.
    unsafe {
        if scrolling {
            let pen = CreatePen(PS_SOLID, 1, COLORREF(color));
            let previous = SelectObject(dc, pen.into());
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
                    let _ = SetPixelV(dc, x, y, COLORREF(color));
                    if let Some((old_x, old_y)) = last {
                        let _ = MoveToEx(dc, old_x, old_y, None);
                        let _ = LineTo(dc, x, y);
                    }
                    last = Some((x, y));
                } else {
                    last = None;
                }
            }
            SelectObject(dc, previous);
            let _ = DeleteObject(pen.into());
        } else if let Some(value) = current {
            let bar = RECT {
                right: bounds.left + (bounds.right - bounds.left) * i32::from(value) / 10_000,
                ..bounds
            };
            let brush = CreateSolidBrush(COLORREF(color));
            FillRect(dc, &raw const bar, brush);
            let _ = DeleteObject(brush.into());
        }
        if dashed {
            let pen = CreatePen(PS_DASH, 1, COLORREF(color));
            let old = SelectObject(dc, pen.into());
            let _ = MoveToEx(dc, bounds.left, bounds.top, None);
            let _ = LineTo(dc, bounds.right - 1, bounds.top);
            let _ = LineTo(dc, bounds.right - 1, bounds.bottom - 1);
            let _ = LineTo(dc, bounds.left, bounds.bottom - 1);
            let _ = LineTo(dc, bounds.left, bounds.top);
            SelectObject(dc, old);
            let _ = DeleteObject(pen.into());
        }
    }
}
