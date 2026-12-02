use std::path::Path;
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MonitorItem},
    skins::{LegacySkin, SkinSettings},
};

#[test]
fn original_xml_layout_and_labels_bind_typed_items_and_keep_unavailable_placements() {
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/xml_test")).unwrap();
    assert_eq!((skin.large.width, skin.large.height), (232, 107));
    assert_eq!((skin.small.width, skin.small.height), (232, 50));
    assert_eq!(skin.font.name, "Microsoft YaHei");
    assert_eq!(skin.font.points, 9);
    let content = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
    let text = skin.text(
        &content,
        &SkinSettings {
            large: true,
            ..Default::default()
        },
    );
    let upload = text
        .iter()
        .find(|v| v.placement.item == Some(MonitorItem::Upload))
        .unwrap();
    assert_eq!(
        (
            upload.placement.x,
            upload.placement.y,
            upload.placement.width
        ),
        (14, 27, 106)
    );
    assert_eq!(upload.label, "上传: ");
    assert_eq!(upload.color, 16_768_959);
    assert_eq!(upload.value, "采样中");
    let total = text
        .iter()
        .find(|v| v.placement.key == "total_speed")
        .unwrap();
    assert_eq!(total.value, "采样中");
    assert_eq!(total.label, "↑↓: ");
    assert_eq!(
        skin.large
            .items
            .iter()
            .find(|v| v.key == "battery")
            .unwrap()
            .plugin_id
            .as_deref(),
        Some("b5R30ITQ")
    );
    assert!(skin.warnings.iter().any(|s| s.contains("battery")));
}

#[test]
fn png_frame_preserves_source_alpha_and_scales_each_layout_once() {
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/xml_test")).unwrap();
    let content = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
    let small = skin
        .render_png(&content, &SkinSettings::default(), 96)
        .unwrap();
    assert_eq!((small.width, small.height), (232, 50));
    // Literal original RGBA (18,33,47,204), premultiplied BGRA from GDI+.
    let offset = (20 * 232 + 220) * 4;
    assert_eq!(small.pixels[offset + 3], 204);
    assert!(small.pixels[offset..offset + 3].iter().all(|&c| c <= 204));
    let large = skin
        .render_png(
            &content,
            &SkinSettings {
                large: true,
                ..Default::default()
            },
            144,
        )
        .unwrap();
    assert_eq!((large.width, large.height), (348, 160));
    assert!(large.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 204)); // opaque text over translucent background
}

#[test]
fn xml_precedence_lite_colors_and_missing_metrics_survive_unavailable_nodes() {
    let root = std::env::temp_dir().join(format!("tm-xml-items-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for name in ["background.bmp", "background_l.bmp"] {
        std::fs::copy(
            Path::new("tests/fixtures/skins/legacy03").join(name),
            root.join(name),
        )
        .unwrap();
    }
    std::fs::write(root.join("skin.ini"), b"[layout]\nwidth_l=999\n").unwrap();
    let xml = r#"<root><skin><text_color>1,2,3,4,5,6,7,8,9</text_color><specify_each_item_color>1</specify_each_item_color><display_text><gpu>GPU &amp; </gpu></display_text></skin><layout text_height="20" no_label="0"><layout_l width="300" height="60"><gpu x="1" y="0" width="90" show="1"/><unknown x="2" y="20" width="90" show="1"/><hdd x="3" y="0" width="90" show="1"/><cpu_freq x="4" y="0" width="90" show="false"/><today_traffic x="5" y="20" width="90" show="1"/></layout_l><layout_s width="100" height="30"><up x="5" width="90" show="1"/></layout_s></layout></root>"#;
    std::fs::write(root.join("skin.xml"), xml).unwrap();
    let skin = LegacySkin::read(&root).unwrap();
    assert_eq!(skin.large.width, 300);
    let content = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
    let text = skin.text(
        &content,
        &SkinSettings {
            large: true,
            ..Default::default()
        },
    );
    let gpu = text
        .iter()
        .find(|p| p.placement.item == Some(MonitorItem::Gpu))
        .unwrap();
    assert_eq!(
        (&*gpu.label, gpu.color, &*gpu.value),
        ("GPU & ", 5, "采样中")
    );
    assert_eq!(
        text.iter()
            .find(|p| p.placement.item == Some(MonitorItem::Disk))
            .unwrap()
            .color,
        6
    );
    let freq = text
        .iter()
        .find(|p| p.placement.item == Some(MonitorItem::CpuFrequency))
        .unwrap();
    assert_eq!(
        (freq.placement.x, freq.color, &*freq.value),
        (4, 8, "采样中")
    );
    // DisplayItem.cpp:117–118 -> Simplified_Chinese.ini:41 (IDS_TRAFFIC_USED).
    let today = text
        .iter()
        .find(|p| p.placement.key == "today_traffic")
        .unwrap();
    assert_eq!((&*today.label, &*today.value), ("总流量: ", "不可用"));
    assert_eq!(
        text.iter()
            .find(|p| p.placement.key == "unknown")
            .unwrap()
            .value,
        "不可用"
    );
    assert_eq!(std::fs::read_to_string(root.join("skin.xml")).unwrap(), xml);
    std::fs::write(root.join("skin.xml"), "<root>\n<layout>\n</root>").unwrap();
    let error = LegacySkin::read(&root).unwrap_err().to_string();
    assert!(error.contains("skin.xml:3:"), "{error}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn original_ini_png_and_xml_choice_restart_with_unchanged_resources_and_four_overrides() {
    use traffic_monitor_rs::skins::SkinSettingsStore;
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/png_default")).unwrap();
    assert!(skin.png);
    assert_eq!((skin.large.width, skin.large.height), (232, 55));
    let content = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
    let frame = skin
        .render_png(
            &content,
            &SkinSettings {
                large: true,
                ..Default::default()
            },
            96,
        )
        .unwrap();
    assert_eq!(&frame.pixels[..4], &[0, 0, 0, 0]);
    assert!(
        frame
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 0 && p[3] < 255)
    );
    let root = std::env::temp_dir().join(format!("tm-xml-restart-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let selected = LegacySkin::read(Path::new("tests/fixtures/skins/xml_test")).unwrap();
    let settings = SkinSettings {
        directory: Some(selected.directory.clone()),
        large: true,
        colors: Some([255, 65280, 16_711_680, 0]),
        labels: Some(["TX ".into(), "RX ".into(), "CPU ".into(), "RAM ".into()]),
        ..Default::default()
    };
    let store = SkinSettingsStore::new(&root);
    store.save(&settings).unwrap();
    let restored = store.load().unwrap();
    assert_eq!(restored, settings);
    let skin = LegacySkin::read(restored.directory.as_ref().unwrap()).unwrap();
    let text = skin.text(&content, &restored);
    let upload = text
        .iter()
        .find(|p| p.placement.item == Some(MonitorItem::Upload))
        .unwrap();
    assert_eq!((&*upload.label, upload.color), ("TX ", 255));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn broken_png_pair_falls_back_together_to_bmp_or_identifies_failed_resource() {
    let root = std::env::temp_dir().join(format!("tm-xml-broken-png-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for name in ["skin.xml", "background.png"] {
        std::fs::copy(
            Path::new("tests/fixtures/skins/xml_test").join(name),
            root.join(name),
        )
        .unwrap();
    }
    std::fs::write(root.join("background_l.png"), b"damaged PNG").unwrap();
    let error = LegacySkin::read(&root).unwrap_err().to_string();
    assert!(error.contains("background_l.png"), "{error}");
    for name in ["background.bmp", "background_l.bmp"] {
        std::fs::copy(
            Path::new("tests/fixtures/skins/legacy03").join(name),
            root.join(name),
        )
        .unwrap();
    }
    let fallback = LegacySkin::read(&root).unwrap();
    assert!(!fallback.png);
    assert_eq!(
        fallback.background_small.file_name().unwrap(),
        "background.bmp"
    );
    assert!(
        fallback
            .warnings
            .iter()
            .any(|s| s.contains("background_l.png"))
    );
    assert_eq!(
        std::fs::read(root.join("background_l.png")).unwrap(),
        b"damaged PNG"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn png_fill_centers_and_crops_instead_of_distorting_the_image() {
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/png_crop")).unwrap();
    let frame = skin
        .render_png(
            &DisplaySettings::default().content(None),
            &SkinSettings {
                large: true,
                ..Default::default()
            },
            96,
        )
        .unwrap();
    // A 40x20 source has red/green/blue/white vertical ten-pixel bands.
    // Filling 20x20 crops the outer red/white bands, leaving green and blue.
    let green = (10 * 20 + 5) * 4;
    let blue = (10 * 20 + 15) * 4;
    assert_eq!(&frame.pixels[green..green + 4], &[0, 255, 0, 255]);
    assert_eq!(&frame.pixels[blue..blue + 4], &[255, 0, 0, 255]);
}
