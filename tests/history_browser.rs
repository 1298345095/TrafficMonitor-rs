use traffic_monitor_rs::{
    history::{DailyTraffic, LocalDate},
    history_browser::{BrowserQuery, Grouping, HistoryBrowser},
};

fn date(year: u16, month: u16, day: u16) -> LocalDate {
    LocalDate::new(year, month, day).unwrap()
}

#[test]
fn an_inclusive_cross_year_range_uses_the_same_totals_in_daily_monthly_and_calendar_views() {
    let rows = vec![
        DailyTraffic {
            date: date(2025, 12, 31),
            upload_bytes: 100,
            download_bytes: 200,
        },
        DailyTraffic {
            date: date(2026, 1, 2),
            upload_bytes: 30,
            download_bytes: 70,
        },
        DailyTraffic {
            date: date(2026, 1, 3),
            upload_bytes: 800,
            download_bytes: 900,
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
