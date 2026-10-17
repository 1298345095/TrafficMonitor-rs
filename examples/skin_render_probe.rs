//! Read-only PNG rendering fixture; no windows, collector or user data are opened.
use std::{fs, path::Path};
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    skins::{LegacySkin, SkinFont, SkinSettings},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("output directory required")?;
    fs::create_dir_all(&output)?;
    for fixture in ["xml_test", "png_default"] {
        let mut skin = LegacySkin::read(&Path::new("tests/fixtures/skins").join(fixture))?;
        // Reference has only the pinned built-ins; unavailable entries are tested separately.
        for p in skin.large.items.iter_mut().chain(&mut skin.small.items) {
            if p.item.is_none() {
                p.show = false;
            }
        }
        let content = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
        for large in [false, true] {
            for dpi in [96, 144] {
                for overrides in [false, true] {
                    let mut settings = SkinSettings {
                        large,
                        ..Default::default()
                    };
                    if overrides {
                        settings.font = Some(SkinFont {
                            name: "Microsoft YaHei".into(),
                            points: 11,
                            style: 3,
                        });
                        settings.colors = Some([255, 65280, 16_711_680, 0]);
                        settings.labels =
                            Some(["TX ".into(), "RX ".into(), "CPU ".into(), "RAM ".into()]);
                    }
                    let frame = skin.render_png(&content, &settings, dpi)?;
                    let name = format!(
                        "{fixture}-{}-{dpi}-{}",
                        if large { "large" } else { "small" },
                        if overrides { "override" } else { "default" }
                    );
                    fs::write(
                        Path::new(&output).join(format!("{name}.bgra")),
                        &frame.pixels,
                    )?;
                    fs::write(
                        Path::new(&output).join(format!("{name}.json")),
                        serde_json::to_vec_pretty(
                            &serde_json::json!({"width":frame.width,"height":frame.height,"dpi":dpi,"large":large,"overrides":overrides}),
                        )?,
                    )?;
                }
            }
        }
    }
    Ok(())
}
