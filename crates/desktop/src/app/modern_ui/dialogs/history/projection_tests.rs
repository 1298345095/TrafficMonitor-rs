use super::*;
use std::cell::Cell;
use traffic_monitor_rs::history_browser::{BrowserRow, TrafficSummary};

fn snapshot() -> super::super::super::Snapshot {
    super::super::super::native_tests::snapshot()
}

fn finish_query(model: &mut History, calls: &Cell<usize>) -> bool {
    let Some((generation, query)) = model.take_query() else {
        return false;
    };
    calls.set(calls.get() + 1);
    model.update(Message::Result(
        generation,
        query.run().map(Box::new).map_err(|error| error.to_string()),
    ));
    true
}

#[test]
fn unchanged_publications_and_presentation_choices_do_not_requery() {
    let mut snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let calls = Cell::new(0);
    assert!(finish_query(&mut model, &calls));
    let result = Arc::clone(model.result.as_ref().unwrap());
    let source = Arc::clone(model.source.as_ref().unwrap());
    for _ in 0..3 {
        model.receive_snapshot(&snapshot);
        assert!(!finish_query(&mut model, &calls));
    }
    Arc::make_mut(snapshot.history.as_mut().unwrap()).status = "save recovered".into();
    model.receive_snapshot(&snapshot);
    assert!(!finish_query(&mut model, &calls));
    assert_eq!(model.status, "save recovered");
    assert!(!Arc::ptr_eq(&source, model.source.as_ref().unwrap()));
    assert!(Arc::ptr_eq(
        snapshot.history.as_ref().unwrap(),
        model.source.as_ref().unwrap()
    ));

    let revision = model.revision;
    let unit = Unit::ALL
        .iter()
        .position(|unit| *unit == Unit::KiB)
        .unwrap();
    let scale = BarScale::ALL
        .iter()
        .position(|scale| *scale == BarScale::Logarithmic)
        .unwrap();
    model.update(Message::Unit(Some(unit)));
    model.update(Message::Scale(Some(scale)));
    assert_eq!(model.revision, revision + 2);
    assert!(model.save_dirty);
    assert!(!finish_query(&mut model, &calls));
    assert!(Arc::ptr_eq(&result, model.result.as_ref().unwrap()));
    assert_eq!(
        model.maximum,
        result
            .rows
            .iter()
            .map(|row| row.traffic.total_bytes)
            .max()
            .unwrap()
    );
    assert_eq!(calls.get(), 1);
}

#[test]
fn apply_and_all_repeat_the_memory_query_even_when_its_inputs_are_unchanged() {
    let snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let calls = Cell::new(0);
    assert!(finish_query(&mut model, &calls));
    let initial = Arc::clone(model.result.as_ref().unwrap());
    for message in [Message::Apply, Message::All] {
        let generation = model.generation;
        model.update(message);
        assert!(finish_query(&mut model, &calls));
        assert_eq!(model.generation, generation + 1);
        assert_eq!(model.result.as_ref().unwrap().as_ref(), initial.as_ref());
        assert!(!finish_query(&mut model, &calls));
    }
    assert_eq!(calls.get(), 3);
}

#[test]
fn presentation_save_recovery_clears_only_its_error_without_a_query() {
    let snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let calls = Cell::new(0);
    assert!(finish_query(&mut model, &calls));
    let unit = Unit::ALL
        .iter()
        .position(|unit| *unit == Unit::Bytes)
        .unwrap();
    model.update(Message::Unit(Some(unit)));
    model.complete_save(Err("write denied".into()));
    assert_eq!(model.save_error, "write denied");
    assert!(!finish_query(&mut model, &calls));
    let scale = BarScale::ALL
        .iter()
        .position(|scale| *scale == BarScale::Logarithmic)
        .unwrap();
    model.update(Message::Scale(Some(scale)));
    model.complete_save(Ok("saved".into()));
    assert_eq!(model.save_error, "");
    assert!(!finish_query(&mut model, &calls));
    assert_eq!(calls.get(), 1);

    model.update(Message::Start("invalid date".into()));
    model.update(Message::Apply);
    assert!(model.take_query().is_none());
    let error = model.error.clone();
    model.complete_save(Err("write denied again".into()));
    model.complete_save(Ok("saved".into()));
    assert_eq!(model.save_error, "");
    assert_eq!(model.error, error);
    assert_ne!(model.error, "");
}

#[test]
fn query_inputs_retain_publications_and_reject_late_results() {
    let mut snapshot = snapshot();
    let first_date = LocalDate::new(2025, 12, 31).unwrap();
    let last_date = LocalDate::new(2026, 1, 2).unwrap();
    let history = Arc::make_mut(snapshot.history.as_mut().unwrap());
    history.rows[0].date = first_date;
    history.rows[1].date = last_date;
    let original_total: u128 = history
        .rows
        .iter()
        .map(|row| u128::from(row.total_bytes()))
        .sum();
    let mut model = History::new(&snapshot);
    let (old_generation, old_query) = model.take_query().unwrap();
    assert!(Arc::ptr_eq(
        old_query.source.as_ref().unwrap(),
        snapshot.history.as_ref().unwrap()
    ));

    Arc::make_mut(snapshot.history.as_mut().unwrap())
        .rows
        .push(DailyTraffic {
            date: LocalDate::new(2026, 1, 1).unwrap(),
            upload_bytes: 0,
            download_bytes: 0,
            unknown_direction_bytes: 1024,
        });
    model.receive_snapshot(&snapshot);
    let (generation, query) = model.take_query().unwrap();
    assert!(generation > old_generation);
    model.update(Message::Result(
        generation,
        query.run().map(Box::new).map_err(|error| error.to_string()),
    ));
    let imported = Arc::clone(model.result.as_ref().unwrap());
    assert_eq!(imported.summary.total_bytes, original_total + 1024);
    assert!(imported.summary.upload_bytes.is_none());
    let old_result = old_query.run().unwrap();
    assert_eq!(old_result.table.summary.total_bytes, original_total);
    model.update(Message::Result(old_generation, Ok(Box::new(old_result))));
    assert!(Arc::ptr_eq(&imported, model.result.as_ref().unwrap()));

    let next_date = LocalDate::new(2026, 1, 3).unwrap();
    snapshot.local_date = next_date;
    Arc::make_mut(snapshot.history.as_mut().unwrap())
        .rows
        .push(DailyTraffic {
            date: next_date,
            upload_bytes: 100,
            download_bytes: 200,
            unknown_direction_bytes: 0,
        });
    model.receive_snapshot(&snapshot);
    model.update(Message::All);
    assert_eq!(model.start, first_date.to_string());
    assert_eq!(model.end, next_date.to_string());
    assert!(finish_query(&mut model, &Cell::new(0)));
    assert_eq!(
        model.result.as_ref().unwrap().summary.total_bytes,
        original_total + 1324
    );
}

#[test]
fn invalid_dates_cancel_previous_generations_and_can_be_corrected() {
    let snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let (generation, query) = model.take_query().unwrap();
    model.update(Message::Start("not a date".into()));
    model.update(Message::Apply);
    assert!(model.take_query().is_none());
    let error = model.error.clone();
    assert_ne!(error, "");
    model.update(Message::Result(
        generation,
        query.run().map(Box::new).map_err(|error| error.to_string()),
    ));
    assert!(model.result.is_none());
    assert_eq!(model.error, error);
    model.update(Message::Start(query.request.start.to_string()));
    model.update(Message::Apply);
    assert!(finish_query(&mut model, &Cell::new(0)));
    assert_eq!(model.error, "");
}

#[test]
fn query_choices_refresh_order_grouping_range_and_calendar() {
    let snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let calls = Cell::new(0);
    assert!(finish_query(&mut model, &calls));
    model.update(Message::Sort(3));
    assert!(finish_query(&mut model, &calls));
    let result = model.result.as_ref().unwrap();
    assert!(result.rows[0].traffic.total_bytes > result.rows[1].traffic.total_bytes);
    model.update(Message::Sort(3));
    assert!(finish_query(&mut model, &calls));
    let result = model.result.as_ref().unwrap();
    assert!(result.rows[0].traffic.total_bytes < result.rows[1].traffic.total_bytes);
    model.update(Message::Grouping(Some(2)));
    assert!(finish_query(&mut model, &calls));
    assert_eq!(model.result.as_ref().unwrap().rows.len(), 1);
    model.update(Message::End(model.start.clone()));
    model.update(Message::Apply);
    assert!(finish_query(&mut model, &calls));
    assert_eq!(model.result.as_ref().unwrap().summary.recorded_days, 1);
    model.update(Message::Calendar(Some(true)));
    assert!(finish_query(&mut model, &calls));
    let weekday = model.calendar_month.as_ref().unwrap().first_weekday;
    let sunday_first = model.settings.sunday_first;
    model.update(Message::Sunday(Some(!sunday_first)));
    assert!(finish_query(&mut model, &calls));
    assert_ne!(
        model.calendar_month.as_ref().unwrap().first_weekday,
        weekday
    );
    assert_eq!(calls.get(), 7);
}

#[test]
fn page_ranges_and_new_results_keep_shared_rows_and_valid_offsets() {
    for (length, page, expected) in [
        (0, 0, 0..0),
        (366, 0, 0..366),
        (367, 1, 366..367),
        (367, 2, 367..367),
        (367, usize::MAX, 367..367),
    ] {
        assert_eq!(page_range(length, page), expected);
    }
    let mut snapshot = snapshot();
    let mut model = History::new(&snapshot);
    let (generation, _) = model.take_query().unwrap();
    let result = QueryResult {
        table: BrowserResult {
            rows: (0..367)
                .map(|index| BrowserRow {
                    label: index.to_string(),
                    traffic: TrafficSummary::default(),
                })
                .collect(),
            summary: TrafficSummary::default(),
        },
        calendar: None,
        maximum: 0,
    };
    model.update(Message::Result(generation, Ok(Box::new(result))));
    let source = Arc::clone(model.result.as_ref().unwrap());
    model.update(Message::Page(true));
    assert_eq!(model.page, 1);
    assert!(model.take_query().is_none());
    assert!(Arc::ptr_eq(&source, model.result.as_ref().unwrap()));
    assert_eq!(
        source.rows[page_range(source.rows.len(), model.page).start].label,
        "366"
    );
    let revision = model.revision;
    model.update(Message::Apply);
    assert_eq!(model.page, 0);
    assert_eq!(model.revision, revision + 1);
    assert!(model.take_query().is_some());
    model.page = 1;
    Arc::make_mut(snapshot.history.as_mut().unwrap()).rows[0].upload_bytes += 1;
    model.receive_snapshot(&snapshot);
    let (generation, query) = model.take_query().unwrap();
    model.update(Message::Result(
        generation,
        query.run().map(Box::new).map_err(|error| error.to_string()),
    ));
    assert_eq!(
        model.page, 0,
        "a shorter accepted result clamps the old page"
    );
}

#[test]
fn empty_all_reads_the_click_time_without_waiting_for_a_new_publication() {
    let mut snapshot = snapshot();
    Arc::make_mut(snapshot.history.as_mut().unwrap())
        .rows
        .clear();
    snapshot.local_date = LocalDate::new(2025, 12, 31).unwrap();
    let mut model = History::new(&snapshot);
    model.select_all_dates(|| LocalDate::new(2025, 12, 31).unwrap());
    assert_eq!(model.start, "2025-12-31");
    // The source and its published date have not changed since the previous click.
    model.select_all_dates(|| LocalDate::new(2026, 1, 1).unwrap());
    assert_eq!(model.start, "2026-01-01");
    assert_eq!(model.end, "2026-01-01");
    assert!(Arc::ptr_eq(
        snapshot.history.as_ref().unwrap(),
        model.source.as_ref().unwrap()
    ));
}
