//! Taskbar geometry shared by reservation, drawing and pointer dispatch.
use super::{Axis, DISPLAY_COLUMNS};
use crate::{
    display_settings::DisplayContent,
    taskbar_appearance::TaskbarLayout,
};
use windows::Win32::Foundation::{RECT, SIZE};

#[derive(Clone, Copy)]
pub(super) struct MeasuredLayout {
    pub axis: Axis,
    pub extent: i32,
    pub items: [RECT; DISPLAY_COLUMNS],
    pub split: [bool; DISPLAY_COLUMNS],
}

pub(super) fn measure_layout(
    text_size: &impl Fn(&str) -> Result<SIZE, String>,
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
        let line = text_size("Mg")?.cy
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
            let label = text_size(&value.label)?.cx;
            let numeric = text_size(&value.value)?.cx;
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
        let columns = measure(text_size, dpi, content)?;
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
    text_size: &impl Fn(&str) -> Result<SIZE, String>,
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
            labels[column] = labels[column].max(text_size(&value.label)?.cx);
            for text in [
                value.value.as_str(),
                hint.strip_prefix(&value.label).unwrap_or(hint),
            ] {
                values[column] = values[column].max(text_size(text)?.cx);
            }
            columns[column] = columns[column].max(labels[column] + values[column]);
            continue;
        }
        let numeric = content
            .process_parts(index)
            .map(|(_, rate)| format!("{rate}    "));
        for text in [numeric.as_ref().unwrap_or(text), hint] {
            let size = text_size(text)?;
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
fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}
