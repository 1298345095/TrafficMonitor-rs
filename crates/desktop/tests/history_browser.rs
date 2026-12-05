use traffic_monitor_rs::{
    history::{DailyTraffic, LocalDate},
    history_browser::{
        BarScale, BrowserQuery, BrowserSettings, Grouping, HistoryBrowser, SortColumn, Unit,
    },
};

fn date(year: u16, month: u16, day: u16) -> LocalDate {
    LocalDate::new(year, month, day).unwrap()
}

#[test]
fn imported_total_only_days_keep_their_total_and_never_invent_upload_or_download() {
    let root =
        std::env::temp_dir().join(format!("tm-history-browser-import-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("history_traffic.dat");
    std::fs::write(&source, b"lines: \"2\"\n2025/12/31 3\n2026/01/02 5\n").unwrap();
    let import = traffic_monitor_rs::history::LegacyHistoryImport::read(&source).unwrap();
    let mut recorder = traffic_monitor_rs::history::HistoryRecorder::open(&root).unwrap();
    recorder.import_legacy(&import).unwrap();
    let browser = HistoryBrowser::new(recorder.rows());
    let mut query = BrowserQuery::range(date(2025, 12, 31), date(2026, 1, 2));
    for grouping in [
        Grouping::Day,
        Grouping::Week,
        Grouping::Month,
        Grouping::Quarter,
        Grouping::Year,
    ] {
        query.grouping = grouping;
        let result = browser.query(&query).unwrap();
        assert_eq!(result.summary.total_bytes, 8192);
        assert_eq!(result.summary.upload_bytes, None);
        assert_eq!(result.summary.download_bytes, None);
        assert!(
            result
                .rows
                .iter()
                .all(|row| row.traffic.upload_bytes.is_none())
        );
    }
    let january = browser.calendar(2026, 1, false).unwrap();
    assert_eq!(january.summary.total_bytes, 5120);
    assert_eq!(january.summary.upload_bytes, None);
    assert_eq!(
        january.days[1].traffic.as_ref().unwrap().download_bytes,
        None
    );
    assert_eq!(recorder.rows()[0].total_bytes(), 5120);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn list_and_calendar_can_sort_by_total_without_changing_the_summary() {
    let browser = HistoryBrowser::new(vec![
        DailyTraffic {
            date: date(2026, 1, 2),
            upload_bytes: 10,
            download_bytes: 20,
            unknown_direction_bytes: 0,
        },
        DailyTraffic {
            date: date(2026, 1, 3),
            upload_bytes: 50,
            download_bytes: 100,
            unknown_direction_bytes: 0,
        },
    ]);
    let mut query = BrowserQuery::range(date(2026, 1, 1), date(2026, 1, 31));
    query.sort = SortColumn::Total;
    let list = browser.query(&query).unwrap();
    let calendar = browser.calendar(2026, 1, true).unwrap().into_result(&query);
    assert_eq!(list.rows[0].label, "2026-01-03");
    assert_eq!(calendar.rows[0].label, "2026-01-03");
    assert_eq!(calendar.rows[0].traffic.total_bytes, 150);
    assert_eq!(list.summary, calendar.summary);
    assert_eq!(calendar.rows.len(), 31);
    query.descending = false;
    assert_eq!(browser.query(&query).unwrap().rows[0].label, "2026-01-02");
}

#[test]
fn view_preferences_round_trip_in_the_user_directory_without_saving_traffic() {
    let root = std::env::temp_dir().join(format!(
        "tm-history-preferences-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let settings = BrowserSettings {
        calendar: true,
        grouping: Grouping::Quarter,
        sort: SortColumn::Total,
        descending: false,
        unit: Unit::MiB,
        sunday_first: false,
        scale: BarScale::Logarithmic,
    };
    settings.save(&root).unwrap();
    assert_eq!(BrowserSettings::load(&root).unwrap(), settings);
    assert!(!root.join("host-traffic.json").exists());
    assert_eq!(Unit::KiB.format(Some(1536)), "1.50 KiB");
    assert_eq!(Unit::Bytes.format(None), "未知");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn weekly_quarterly_and_yearly_groups_share_exact_totals_and_keep_calendar_years_separate() {
    let browser = HistoryBrowser::new(vec![
        DailyTraffic {
            date: date(2025, 12, 31),
            upload_bytes: 5,
            download_bytes: 15,
            unknown_direction_bytes: 0,
        },
        DailyTraffic {
            date: date(2026, 1, 1),
            upload_bytes: 30,
            download_bytes: 50,
            unknown_direction_bytes: 0,
        },
        DailyTraffic {
            date: date(2026, 4, 1),
            upload_bytes: 100,
            download_bytes: 200,
            unknown_direction_bytes: 0,
        },
    ]);
    let mut query = BrowserQuery::range(date(2025, 12, 31), date(2026, 4, 1));
    for grouping in [Grouping::Week, Grouping::Quarter, Grouping::Year] {
        query.grouping = grouping;
        let result = browser.query(&query).unwrap();
        assert_eq!(result.summary.total_bytes, 400);
        assert_eq!(result.summary.upload_bytes, Some(135));
        assert_eq!(result.summary.download_bytes, Some(265));
        assert_eq!(
            result.rows.len(),
            if grouping == Grouping::Year { 2 } else { 3 }
        );
    }
    assert_eq!(browser.calendar(2024, 2, true).unwrap().days.len(), 29);
    assert_eq!(browser.calendar(2026, 2, false).unwrap().days.len(), 28);
    assert!(browser.calendar(2026, 13, true).is_err());
    assert!(
        browser
            .query(&BrowserQuery::range(date(2026, 1, 2), date(2026, 1, 1)))
            .is_err()
    );
}

#[test]
fn an_inclusive_cross_year_range_uses_the_same_totals_in_daily_monthly_and_calendar_views() {
    let rows = vec![
        DailyTraffic {
            date: date(2025, 12, 31),
            upload_bytes: 100,
            download_bytes: 200,
            unknown_direction_bytes: 0,
        },
        DailyTraffic {
            date: date(2026, 1, 2),
            upload_bytes: 30,
            download_bytes: 70,
            unknown_direction_bytes: 0,
        },
        DailyTraffic {
            date: date(2026, 1, 3),
            upload_bytes: 800,
            download_bytes: 900,
            unknown_direction_bytes: 0,
        },
    ];
    let browser = HistoryBrowser::new(rows);
    let mut query = BrowserQuery::range(date(2025, 12, 31), date(2026, 1, 2));
    let daily = browser.query(&query).unwrap();
    assert_eq!(daily.summary.total_bytes, 400);
    assert_eq!(daily.summary.upload_bytes, Some(130));
    assert_eq!(daily.summary.download_bytes, Some(270));
    assert_eq!(daily.rows.len(), 2);
    query.grouping = Grouping::Month;
    let months = browser.query(&query).unwrap();
    assert_eq!(months.summary, daily.summary);
    assert_eq!(months.rows.len(), 2);
    let january = browser.calendar(2026, 1, false).unwrap();
    assert_eq!(january.days.len(), 31);
    assert!(january.days[0].traffic.is_none());
    assert_eq!(january.days[1].traffic.as_ref().unwrap().total_bytes, 100);
    assert_eq!(january.summary.total_bytes, 1800);
    assert_eq!(
        browser
            .query(&BrowserQuery::range(date(2026, 1, 1), date(2026, 1, 1)))
            .unwrap()
            .summary
            .total_bytes,
        0
    );
}

#[test]
fn linear_and_logarithmic_bars_preserve_zero_and_range_maximum_in_every_unit() {
    for scale in BarScale::ALL {
        assert_eq!(scale.fraction(0, 0), 0.0);
        assert_eq!(scale.fraction(0, 1_000_000), 0.0);
        assert_eq!(scale.fraction(1_000_000, 1_000_000), 1.0);
        assert_eq!(scale.fraction(u128::MAX, u128::MAX), 1.0);
        assert!(scale.fraction(1, u128::MAX).is_finite());
        assert!(scale.fraction(10, 1_000_000) < scale.fraction(100, 1_000_000));
    }
    assert_eq!(BarScale::Linear.fraction(100, 1000), 0.1);
    assert!(BarScale::Logarithmic.fraction(100, 1000) > 0.6);
    let total_only = DailyTraffic {
        date: date(2026, 1, 1),
        upload_bytes: 0,
        download_bytes: 0,
        unknown_direction_bytes: 100,
    };
    let result = HistoryBrowser::new(vec![total_only])
        .query(&BrowserQuery::range(date(2026, 1, 1), date(2026, 1, 1)))
        .unwrap();
    assert_eq!(result.rows[0].traffic.upload_bytes, None);
    assert_eq!(result.rows[0].traffic.download_bytes, None);
    for unit in Unit::ALL {
        let _ = unit.format(Some(result.rows[0].traffic.total_bytes));
        assert_eq!(
            BarScale::Logarithmic.fraction(result.rows[0].traffic.total_bytes, 100),
            1.0
        );
    }
}

#[test]
fn older_view_preferences_default_to_linear_and_invalid_new_scale_is_rejected() {
    let root = std::env::temp_dir().join(format!("tm-history-scale-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    BrowserSettings::default().save(&root).unwrap();
    let path = root.join("history-view.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("scale");
    value["version"] = 1.into();
    value["unit"] = 0.into();
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(
        BrowserSettings::load(&root).unwrap().scale,
        BarScale::Linear
    );
    value["scale"] = 3.into();
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(BrowserSettings::load(&root).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn automatic_units_cover_binary_boundaries_large_totals_and_unknown_directions() {
    for (bytes, expected) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.00 KiB"),
        (1536, "1.50 KiB"),
        (1_048_575, "1023.99 KiB"),
        (1_048_576, "1.00 MiB"),
        (1_073_741_824, "1.00 GiB"),
        (1_099_511_627_776, "1.00 TiB"),
        (1_u128 << 80, "1.00 YiB"),
        (u128::MAX, "281474976710655.99 YiB"),
    ] {
        assert_eq!(Unit::Automatic.format(Some(bytes)), expected);
    }
    assert_eq!(Unit::Automatic.format(None), "未知");
    assert_eq!(Unit::Bytes.format(Some(1_073_741_824)), "1073741824 B");
    assert_eq!(BrowserSettings::default().unit, Unit::Automatic);
}

#[test]
fn legacy_bytes_preferences_become_automatic_and_new_explicit_units_round_trip() {
    let root = std::env::temp_dir().join(format!("tm-history-auto-units-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("history-view.json");
    let neighbor = root.join(format!("history-view.{}.tmp", std::process::id()));
    std::fs::write(&neighbor, b"another writer").unwrap();
    for (legacy_unit, expected) in [
        (0, Unit::Automatic),
        (1, Unit::KiB),
        (2, Unit::MiB),
        (3, Unit::GiB),
    ] {
        let original = serde_json::json!({"version":1,"calendar":true,"grouping":2,"sort":3,"descending":false,"unit":legacy_unit,"sunday_first":false});
        let bytes = serde_json::to_vec(&original).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let loaded = BrowserSettings::load(&root).unwrap();
        assert_eq!(loaded.unit, expected);
        assert!(loaded.calendar);
        assert_eq!(loaded.grouping, Grouping::Month);
        assert_eq!(loaded.sort, SortColumn::Total);
        assert!(!loaded.descending && !loaded.sunday_first);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            bytes,
            "loading must not write preferences or traffic"
        );
    }
    for unit in Unit::ALL {
        let settings = BrowserSettings {
            unit,
            ..BrowserSettings::default()
        };
        settings.save(&root).unwrap();
        assert_eq!(BrowserSettings::load(&root).unwrap(), settings);
    }
    assert!(!root.join("host-traffic.json").exists());
    assert_eq!(std::fs::read(&neighbor).unwrap(), b"another writer");
    std::fs::remove_dir_all(root).unwrap();
}
