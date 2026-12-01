//! Skin value decoding shared by skin.ini and confirmed host override candidates.
//! The caller supplies section values; this adapter has no host-import dependency.
use super::{SkinFont, invalid, parse_bool, validate_font};
use std::io;

pub(crate) fn font_from<'a>(get: impl Fn(&str) -> Option<&'a str>) -> io::Result<Option<SkinFont>> {
    if ["font_name", "font_size", "font_style"]
        .iter()
        .all(|key| get(key).is_none())
    {
        return Ok(None);
    }
    let font = SkinFont {
        name: get("font_name").unwrap_or("微软雅黑").into(),
        points: get("font_size")
            .unwrap_or("10")
            .parse()
            .map_err(|_| invalid("font_size 须为整数"))?,
        style: get("font_style")
            .unwrap_or("0")
            .parse()
            .map_err(|_| invalid("font_style 须为 0–15"))?,
    };
    validate_font(&font)?;
    Ok(Some(font))
}

pub(crate) fn colors_from<'a>(
    get: impl Fn(&str) -> Option<&'a str>,
    default: u32,
) -> io::Result<Option<[u32; 4]>> {
    let Some(raw) = get("text_color") else {
        return Ok(None);
    };
    let values: Vec<u32> = raw
        .split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            s.trim()
                .parse()
                .map_err(|_| invalid("text_color 须为逗号分隔的 COLORREF 整数"))
        })
        .collect::<io::Result<_>>()?;
    if values.iter().any(|v| *v > 0x00ff_ffff) {
        return Err(invalid("text_color 须为 0–16777215"));
    }
    let each = get("specify_each_item_color")
        .map(|v| parse_bool(v).ok_or_else(|| invalid("specify_each_item_color 须为布尔值")))
        .transpose()?;
    let first = values.first().copied().unwrap_or(default);
    Ok(Some(std::array::from_fn(|i| {
        if each.unwrap_or(false) {
            values.get(i).copied().unwrap_or(first)
        } else {
            first
        }
    })))
}
