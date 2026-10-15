use traffic_monitor_rs::{
    history::{DailyTraffic, LocalDate},
    history_browser::{BrowserQuery, BrowserSettings, Grouping, HistoryBrowser, SortColumn, Unit},
};

fn date(year: u16, month: u16, day: u16) -> LocalDate {
    LocalDate::new(year, month, day).unwrap()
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
