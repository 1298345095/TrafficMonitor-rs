use std::net::IpAddr;
#[path = "support/geolocation.rs"]
mod fixture;
use fixture::{single_v4, single_v6};
use traffic_monitor_rs::geolocation::{IpFamily, Region, xdb::Xdb};

#[test]
fn single_bucket_and_last_ipv4_address_return_all_region_fields() {
    let db = Xdb::from_bytes(
        single_v4("Australia|Queensland|Brisbane|Fixture ISP|AU"),
        IpFamily::V4,
    )
    .unwrap();
    let result = db.lookup("1.0.0.255".parse::<IpAddr>().unwrap()).unwrap();
    assert_eq!(
        result,
        Some(Region {
            country: "Australia".into(),
            province: "Queensland".into(),
            city: "Brisbane".into(),
            isp: "Fixture ISP".into(),
            iso: "AU".into()
        })
    );
}

#[test]
fn ipv6_database_uses_network_order_and_inclusive_last_segment() {
    let db = Xdb::from_bytes(
        single_v6("Japan|Tokyo|Tokyo|Fixture IPv6 ISP|JP"),
        IpFamily::V6,
    )
    .unwrap();
    assert_eq!(
        db.lookup("2400::ffff".parse().unwrap())
            .unwrap()
            .unwrap()
            .isp,
        "Fixture IPv6 ISP"
    );
    assert_eq!(db.lookup("2400::1:0".parse().unwrap()).unwrap(), None);
    assert_eq!(db.lookup("2401::1".parse().unwrap()).unwrap(), None);
    assert!(db.lookup("1.0.0.1".parse().unwrap()).is_err());
}

#[test]
fn malformed_vector_is_a_database_error_before_any_query() {
    let mut bytes = single_v4("Australia|Queensland|Brisbane|ISP|AU");
    let bucket = 256 + 256 * 8;
    let start = u32::from_le_bytes(bytes[bucket..bucket + 4].try_into().unwrap());
    bytes[bucket..bucket + 4].copy_from_slice(&(start + 1).to_le_bytes());
    assert!(Xdb::from_bytes(bytes, IpFamily::V4).is_err());
}

#[test]
fn region_formatting_matches_the_current_chinese_and_baseline_english_paths() {
    use traffic_monitor_rs::geolocation::GeoLanguage;
    let db = Xdb::from_bytes(
        single_v4("Australia|Queensland|Brisbane|Fixture ISP|AU"),
        IpFamily::V4,
    )
    .unwrap();
    let region = db.lookup("1.0.0.1".parse().unwrap()).unwrap().unwrap();
    assert_eq!(
        region.text(GeoLanguage::Chinese),
        "澳大利亚 Queensland Brisbane Fixture ISP"
    );
    assert_eq!(
        region.text(GeoLanguage::English),
        "Australia Queensland Brisbane Fixture ISP"
    );
    let region = Region {
        country: "中国".into(),
        province: "浙江".into(),
        city: "0".into(),
        isp: "测试运营商".into(),
        iso: "CN".into(),
    };
    assert_eq!(region.text(GeoLanguage::Chinese), "中国 浙江 测试运营商");
    assert_eq!(region.text(GeoLanguage::English), "China");
}

#[test]
fn local_reserved_and_fake_addresses_never_claim_geographic_locations() {
    use traffic_monitor_rs::geolocation::{
        SpecialAddress::{Local, Reserved},
        classify,
    };
    for address in [
        "0.1.2.3",
        "10.1.2.3",
        "127.0.0.1",
        "169.254.2.3",
        "172.16.0.1",
        "192.168.1.1",
        "100.64.0.1",
        "224.0.0.1",
        "::1",
        "fc00::1",
        "fe80::1",
        "::ffff:192.168.1.1",
    ] {
        assert_eq!(classify(address.parse().unwrap()), Some(Local), "{address}");
    }
    for address in [
        "192.0.0.1",
        "192.0.2.1",
        "192.88.99.1",
        "198.18.0.1",
        "198.19.255.255",
        "198.51.100.1",
        "203.0.113.1",
        "233.252.0.1",
        "240.0.0.1",
        "::",
        "ff02::1",
        "100::1",
        "64:ff9b::1",
        "2001:db8::1",
        "2001::1",
        "2002::1",
    ] {
        assert_eq!(
            classify(address.parse().unwrap()),
            Some(Reserved),
            "{address}"
        );
    }
    for address in [
        "1.0.0.1",
        "100.63.255.255",
        "100.128.0.1",
        "172.15.255.255",
        "172.32.0.1",
        "198.17.255.255",
        "198.20.0.1",
        "2400::1",
        "100:0:0:1::1",
        "64:ff9a::1",
        "2001:db9::1",
        "::ffff:1.0.0.1",
    ] {
        assert_eq!(classify(address.parse().unwrap()), None, "{address}");
    }
}

#[test]
fn offline_database_distinguishes_match_no_match_missing_family_and_bad_database() {
    use traffic_monitor_rs::geolocation::{GeoDatabase, GeoPaths, GeoResult};
    let root = std::env::temp_dir().join(format!("tm-geo-database-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    std::fs::write(
        &paths.ipv4,
        single_v4("Australia|Queensland|Brisbane|ISP|AU"),
    )
    .unwrap();
    let db = GeoDatabase::load(&paths);
    assert!(matches!(
        db.lookup("1.0.0.1".parse().unwrap()),
        GeoResult::Found(_)
    ));
    assert_eq!(db.lookup("1.1.0.1".parse().unwrap()), GeoResult::NoMatch);
    assert_eq!(
        db.lookup("2400::1".parse().unwrap()),
        GeoResult::FamilyMissing(IpFamily::V6)
    );
    std::fs::write(&paths.ipv6, b"not an xdb").unwrap();
    let db = GeoDatabase::load(&paths);
    assert!(matches!(
        db.lookup("2400::1".parse().unwrap()),
        GeoResult::InvalidDatabase {
            family: IpFamily::V6,
            ..
        }
    ));
    assert_eq!(
        db.lookup("127.0.0.1".parse().unwrap()),
        GeoResult::Special(traffic_monitor_rs::geolocation::SpecialAddress::Local)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn slow_background_load_does_not_block_and_old_endpoints_do_not_replace_the_current_selection() {
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    use traffic_monitor_rs::geolocation::{GeoCache, GeoDatabase, GeoPaths, GeoResult};
    let root = std::env::temp_dir().join(format!("tm-geo-worker-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    std::fs::write(
        &paths.ipv4,
        single_v4("Australia|Queensland|Brisbane|ISP|AU"),
    )
    .unwrap();
    let (started, starts) = mpsc::channel();
    let (release, releases) = mpsc::channel();
    let mut cache = GeoCache::with_loader(paths, true, move |paths| {
        started.send(()).unwrap();
        releases.recv().unwrap();
        GeoDatabase::load(paths)
    })
    .unwrap();
    let old = "1.0.0.1".parse().unwrap();
    let new = "1.1.0.1".parse().unwrap();
    cache.refresh(&[old]);
    assert_eq!(cache.result(old), GeoResult::Pending);
    assert!(
        starts.recv_timeout(Duration::from_secs(5)).is_ok(),
        "database load must run in the background"
    );
    let now = Instant::now();
    cache.refresh(&[new]);
    assert!(
        now.elapsed() < Duration::from_secs(1),
        "selection refresh waits for no file I/O"
    );
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while cache.result(new) == GeoResult::Pending && Instant::now() < deadline {
        cache.refresh(&[new]);
        std::thread::yield_now();
    }
    assert_eq!(cache.result(new), GeoResult::NoMatch);
    assert!(matches!(cache.result(old), GeoResult::Unavailable { .. }));
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

fn wait_geo(cache: &mut traffic_monitor_rs::geolocation::GeoCache, addresses: &[IpAddr]) {
    use std::time::{Duration, Instant};
    use traffic_monitor_rs::geolocation::GeoResult;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        cache.refresh(addresses);
        if addresses
            .iter()
            .all(|address| cache.result(*address) != GeoResult::Pending)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "offline background lookup timed out"
        );
        std::thread::yield_now();
    }
}

#[test]
fn replacing_a_local_database_invalidates_both_found_and_no_match_results() {
    use traffic_monitor_rs::geolocation::{GeoCache, GeoPaths, GeoResult};
    let root = std::env::temp_dir().join(format!("tm-geo-reload-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    std::fs::write(
        &paths.ipv4,
        single_v4("Australia|Queensland|Brisbane|First ISP|AU"),
    )
    .unwrap();
    let mut cache = GeoCache::start(paths.clone(), true).unwrap();
    let addresses = ["1.0.0.1".parse().unwrap(), "1.1.0.1".parse().unwrap()];
    wait_geo(&mut cache, &addresses);
    assert!(matches!(cache.result(addresses[0]), GeoResult::Found(_)));
    assert_eq!(cache.result(addresses[1]), GeoResult::NoMatch);
    let mut replacement = single_v4("Japan|Tokyo|Tokyo|Replacement ISP|JP");
    let index = u32::from_le_bytes(replacement[8..12].try_into().unwrap()) as usize;
    replacement[index..index + 4].copy_from_slice(&0x0101_0000_u32.to_le_bytes());
    replacement[index + 4..index + 8].copy_from_slice(&0x0101_00ff_u32.to_le_bytes());
    let bucket = 256 + 256 * 8;
    replacement.copy_within(bucket..bucket + 8, bucket + 8);
    replacement[bucket..bucket + 8].fill(0);
    std::fs::write(&paths.ipv4, replacement).unwrap();
    cache.reload(paths);
    assert_eq!(cache.result(addresses[0]), GeoResult::Pending);
    wait_geo(&mut cache, &addresses);
    assert_eq!(cache.result(addresses[0]), GeoResult::NoMatch);
    assert!(
        matches!(cache.result(addresses[1]), GeoResult::Found(region) if region.isp == "Replacement ISP")
    );
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn disabled_database_issues_no_load_and_hides_results_until_reenabled() {
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    use traffic_monitor_rs::geolocation::{GeoCache, GeoDatabase, GeoPaths, GeoResult};
    let (started, starts) = mpsc::channel();
    let (release, releases) = mpsc::channel();
    let paths = GeoPaths::in_root(&std::env::temp_dir().join("tm-geo-intentionally-absent"));
    let mut cache = GeoCache::with_loader(paths.clone(), false, move |paths| {
        started.send(()).unwrap();
        releases.recv().unwrap();
        GeoDatabase::load(paths)
    })
    .unwrap();
    let address = "1.0.0.1".parse().unwrap();
    cache.refresh(&[address]);
    cache.reload(paths);
    cache.refresh(&[address]);
    assert_eq!(cache.result(address), GeoResult::Disabled);
    assert!(matches!(starts.try_recv(), Err(mpsc::TryRecvError::Empty)));
    cache.set_enabled(true);
    cache.refresh(&[address]);
    assert_eq!(cache.result(address), GeoResult::Pending);
    starts.recv_timeout(Duration::from_secs(5)).unwrap();
    cache.set_enabled(false);
    assert_eq!(cache.result(address), GeoResult::Disabled);
    let now = Instant::now();
    drop(cache);
    assert!(
        now.elapsed() < Duration::from_secs(1),
        "closing never joins a blocked database load"
    );
    release.send(()).unwrap();
}

#[test]
fn malformed_region_payload_is_rejected_when_loading_the_database() {
    let mut bytes = single_v4("Australia|Queensland|Brisbane|ISP|AU");
    bytes[256 + 524_288] = 0xff;
    assert!(Xdb::from_bytes(bytes, IpFamily::V4).is_err());
}

#[test]
fn final_ffff_vector_accepts_the_observed_one_past_last_record_sentinel() {
    let mut bytes = single_v4("Reserved|0|0|0|0");
    let index = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let offset = index as usize;
    bytes[offset..offset + 4].copy_from_slice(&0xffff_ff00_u32.to_le_bytes());
    bytes[offset + 4..offset + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[256 + 256 * 8..256 + 256 * 8 + 8].fill(0);
    let vector = 256 + 524_288 - 8;
    bytes[vector..vector + 4].copy_from_slice(&index.to_le_bytes());
    bytes[vector + 4..vector + 8].copy_from_slice(&(index + 14).to_le_bytes());
    let db = Xdb::from_bytes(bytes, IpFamily::V4).unwrap();
    assert_eq!(
        db.lookup("255.255.255.255".parse().unwrap())
            .unwrap()
            .unwrap()
            .country,
        "Reserved"
    );
}

#[test]
fn version_family_and_corrupt_data_fail_separately_from_absent_matches() {
    let valid = single_v4("Australia|Queensland|Brisbane|ISP|AU");
    let mut v2 = valid.clone();
    v2[0..2].copy_from_slice(&2_u16.to_le_bytes());
    assert!(
        Xdb::from_bytes(v2, IpFamily::V4)
            .unwrap()
            .lookup("1.0.0.0".parse().unwrap())
            .unwrap()
            .is_some()
    );
    assert!(Xdb::from_bytes(valid.clone(), IpFamily::V6).is_err());
    let mut future = valid.clone();
    future[0..2].copy_from_slice(&4_u16.to_le_bytes());
    assert!(Xdb::from_bytes(future, IpFamily::V4).is_err());
    let mut pointer_width = valid.clone();
    pointer_width[18..20].copy_from_slice(&8_u16.to_le_bytes());
    assert!(Xdb::from_bytes(pointer_width, IpFamily::V4).is_err());
    assert!(Xdb::from_bytes(valid[..100].to_vec(), IpFamily::V4).is_err());
    assert!(Xdb::from_bytes(single_v4("Country|Only|Four|Fields"), IpFamily::V4).is_err());
    let mut pointer = valid;
    let index = u32::from_le_bytes(pointer[8..12].try_into().unwrap()) as usize;
    pointer[index + 10..index + 14].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Xdb::from_bytes(pointer, IpFamily::V4).is_err());
}

#[test]
fn first_and_final_record_in_a_multi_record_bucket_are_both_inclusive() {
    let mut bytes = single_v4("Australia|Queensland|Brisbane|ISP|AU");
    let first = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let mut record = bytes[first..first + 14].to_vec();
    record[..4].copy_from_slice(&0x0100_0100_u32.to_le_bytes());
    record[4..8].copy_from_slice(&0x0100_01ff_u32.to_le_bytes());
    let final_index = u32::try_from(bytes.len()).unwrap();
    bytes.extend_from_slice(&record);
    bytes[12..16].copy_from_slice(&final_index.to_le_bytes());
    let bucket = 256 + 256 * 8;
    bytes[bucket + 4..bucket + 8].copy_from_slice(&final_index.to_le_bytes());
    let db = Xdb::from_bytes(bytes, IpFamily::V4).unwrap();
    for address in ["1.0.0.0", "1.0.0.255", "1.0.1.0", "1.0.1.255"] {
        assert!(
            db.lookup(address.parse().unwrap()).unwrap().is_some(),
            "{address}"
        );
    }
    assert_eq!(db.lookup("1.0.2.0".parse().unwrap()).unwrap(), None);
}

#[test]
fn bounded_queue_observes_endpoints_beyond_one_channel_capacity() {
    use traffic_monitor_rs::geolocation::{GeoCache, GeoPaths, GeoResult};
    let root = std::env::temp_dir().join(format!("tm-geo-queue-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    std::fs::write(
        &paths.ipv4,
        single_v4("Australia|Queensland|Brisbane|ISP|AU"),
    )
    .unwrap();
    let mut cache = GeoCache::start(paths, true).unwrap();
    let addresses: Vec<_> = (1..=40)
        .map(|last| std::net::Ipv4Addr::new(1, 0, 0, last).into())
        .collect();
    wait_geo(&mut cache, &addresses);
    assert!(
        addresses
            .iter()
            .all(|address| matches!(cache.result(*address), GeoResult::Found(_)))
    );
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn display_switch_persists_and_an_unreadable_newer_configuration_is_not_overwritten() {
    use traffic_monitor_rs::geolocation::GeoSettings;
    let root = std::env::temp_dir().join(format!("tm-geo-settings-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    assert!(GeoSettings::load(&root).unwrap().enabled);
    GeoSettings { enabled: false }.save(&root).unwrap();
    assert!(!GeoSettings::load(&root).unwrap().enabled);
    let path = root.join("geolocation-settings.json");
    let newer = br#"{"version":2,"enabled":false}"#;
    std::fs::write(&path, newer).unwrap();
    assert!(GeoSettings { enabled: true }.save(&root).is_err());
    assert_eq!(std::fs::read(path).unwrap(), newer);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn display_states_keep_missing_invalid_pending_and_no_match_distinct() {
    use traffic_monitor_rs::geolocation::{GeoLanguage, GeoResult, SpecialAddress};
    let states = [
        GeoResult::Pending,
        GeoResult::NoMatch,
        GeoResult::FamilyMissing(IpFamily::V6),
        GeoResult::InvalidDatabase {
            family: IpFamily::V6,
            error: "fixture corruption".into(),
        },
        GeoResult::Unavailable {
            error: "fixture read failure".into(),
        },
        GeoResult::Special(SpecialAddress::Reserved),
    ];
    let chinese: std::collections::BTreeSet<_> = states
        .iter()
        .map(|state| state.text(GeoLanguage::Chinese))
        .collect();
    assert_eq!(chinese.len(), states.len());
    assert!(chinese.iter().all(|text| !text.is_empty()));
    assert_eq!(GeoResult::Disabled.text(GeoLanguage::Chinese), "");
    assert_eq!(GeoResult::NoMatch.text(GeoLanguage::English), "No match");
}

#[test]
fn an_explicit_unknown_region_is_no_match_rather_than_a_blank_success() {
    use traffic_monitor_rs::geolocation::{GeoDatabase, GeoPaths, GeoResult};
    let root = std::env::temp_dir().join(format!("tm-geo-unknown-{}", std::process::id()));
    std::fs::create_dir_all(root.join("geolocation")).unwrap();
    let paths = GeoPaths::in_root(&root);
    std::fs::write(&paths.ipv4, single_v4("0|0|0|0|0")).unwrap();
    let database = GeoDatabase::load(&paths);
    assert_eq!(
        database.lookup("1.0.0.1".parse().unwrap()),
        GeoResult::NoMatch
    );
    std::fs::remove_dir_all(root).unwrap();
}
