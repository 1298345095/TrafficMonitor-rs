//! WIC/Direct2D offscreen PNG previews.
use super::{LegacySkin, SkinSettings};
use crate::display_settings::DisplayContent;
use windows::Win32::Foundation::E_INVALIDARG;
use windows_result::Error;

/// A top-down premultiplied BGRA frame for read-only previews.
pub struct RenderedSkin {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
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
    ) -> windows_result::Result<RenderedSkin> {
        if !self.png {
            return Err(Error::new(E_INVALIDARG, "皮肤未使用 PNG 背景"));
        }
        super::direct2d::Renderer::new(self)?.render(self, settings, content, dpi)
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
        let renderer = super::super::direct2d::Renderer::new(&model).unwrap();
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
