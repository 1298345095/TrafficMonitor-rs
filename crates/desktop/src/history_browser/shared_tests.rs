use super::*;

#[test]
fn shared_inputs_retain_publications_and_preserve_last_duplicate_date() {
    let date = |day| LocalDate::new(2026, 1, day).unwrap();
    let snapshot = Arc::new(HistorySnapshot {
        rows: vec![
            DailyTraffic {
                date: date(2),
                upload_bytes: 10,
                download_bytes: 20,
                unknown_direction_bytes: 0,
            },
            DailyTraffic {
                date: date(1),
                upload_bytes: 0,
                download_bytes: 0,
                unknown_direction_bytes: 50,
            },
            DailyTraffic {
                date: date(2),
                upload_bytes: 100,
                download_bytes: 200,
                unknown_direction_bytes: 0,
            },
        ],
        status: String::new(),
        error: None,
    });
    let shared = HistoryBrowser::from_snapshot(Arc::clone(&snapshot));
    let HistoryRows::Shared(retained) = &shared.rows else {
        panic!("a shared input was copied into owned rows");
    };
    assert!(Arc::ptr_eq(retained, &snapshot));
    let owned = HistoryBrowser::new(snapshot.rows.clone());
    let mut query = BrowserQuery::range(date(1), date(31));
    for grouping in [Grouping::Day, Grouping::Month, Grouping::Year] {
        query.grouping = grouping;
        let result = shared.query(&query).unwrap();
        assert_eq!(result, owned.query(&query).unwrap());
        assert_eq!(result.summary.total_bytes, 350);
        assert!(result.summary.upload_bytes.is_none());
    }
    for sunday_first in [false, true] {
        let calendar = shared.calendar(2026, 1, sunday_first).unwrap();
        assert_eq!(calendar, owned.calendar(2026, 1, sunday_first).unwrap());
        assert_eq!(calendar.days[1].traffic.as_ref().unwrap().total_bytes, 300);
    }
}
