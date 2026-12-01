use std::path::PathBuf;
use traffic_monitor_rs::geolocation::{GeoSettings, update::GeoUpdateSettings};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("tm-geodb-{name}-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn database_settings_keep_seven_day_default_and_share_the_existing_display_switch() {
    let fixture = Fixture::new("settings");
    let mut settings = GeoUpdateSettings::load(&fixture.0).unwrap();
    assert!(settings.enabled);
    assert_eq!(settings.update_days, 7);
    assert!(settings.proxy.is_empty());
    settings.update_days = 14;
    settings.proxy = "socks5://user:pass@127.0.0.1:1080".into();
    settings.save(&fixture.0).unwrap();
    GeoSettings { enabled: false }.save(&fixture.0).unwrap();
    let saved = GeoUpdateSettings::load(&fixture.0).unwrap();
    assert!(!saved.enabled);
    assert_eq!(saved.update_days, 14);
    assert_eq!(saved.proxy, settings.proxy);
    let bytes = std::fs::read(fixture.0.join("geolocation-settings.json")).unwrap();
    settings.update_days = 0;
    assert!(settings.save(&fixture.0).is_err());
    assert_eq!(
        std::fs::read(fixture.0.join("geolocation-settings.json")).unwrap(),
        bytes
    );
}

#[test]
fn ending_the_desktop_stops_new_updates_without_changing_the_saved_enabled_preference() {
    use traffic_monitor_rs::geolocation::update::{GeoSources, GeoUpdateManager};
    let fixture = Fixture::new("shutdown");
    let settings = GeoUpdateSettings::default();
    settings.save(&fixture.0).unwrap();
    let original = std::fs::read(fixture.0.join("geolocation-settings.json")).unwrap();
    let mut manager = GeoUpdateManager::with_sources(
        fixture.0.clone(),
        settings,
        GeoSources {
            ipv4: vec![],
            ipv6: vec![],
        },
    )
    .unwrap();
    manager.shutdown();
    manager.tick(std::time::SystemTime::now());
    assert!(!manager.request_update(std::time::SystemTime::now()));
    assert!(!manager.status().running);
    assert_eq!(
        std::fs::read(fixture.0.join("geolocation-settings.json")).unwrap(),
        original
    );
    assert!(GeoUpdateSettings::load(&fixture.0).unwrap().enabled);
}
#[test]
fn updater_initialization_template_is_english_without_interpreting_provider_braces() {
    let catalog = traffic_monitor_rs::localization::Catalog::new("en-US");
    let detail = "provider {raw} error";
    let rendered = catalog.format("ui.could_not_initialize_the_updater", &[detail]);
    assert_eq!(
        rendered.text,
        "Could not initialize the updater: provider {raw} error"
    );
    assert!(rendered.fallback.is_none());
}
