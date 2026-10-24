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
