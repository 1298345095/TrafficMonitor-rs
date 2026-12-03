use super::{
    Arc, Feature, HistoryRange, Message, NetworkUnit, Process, ProcessDetailsModel,
    ProcessDetailsRow, ProcessHistoryView, ProcessSort, row_key,
};
use traffic_monitor_rs::display_settings::DisplaySettings;

fn snapshot() -> super::super::super::Snapshot {
    super::super::super::native_tests::snapshot()
}

fn open_details(snapshot: &super::super::super::Snapshot) -> Process {
    let mut model = Process::new(snapshot, Feature::Details);
    model.receive_view(snapshot);
    assert!(model.project_rows(None));
    model
}

#[test]
fn local_sort_expansion_selection_and_units_update_the_expected_projection() {
    let mut snapshot = snapshot();
    let mut model = open_details(&snapshot);
    let first = Arc::clone(&model.rows);
    model.receive_view(&snapshot);
    model.project_rows(None);
    assert!(Arc::ptr_eq(&first, &model.rows));

    let sort = ProcessSort::ALL
        .iter()
        .position(|sort| *sort == ProcessSort::Name)
        .unwrap();
    model.update(Message::Sort(Some(sort)));
    model.update(Message::Descending(false));
    model.project_rows(None);
    assert_eq!(
        model
            .rows
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        [
            "EasyCLIProxyAPI.exe",
            "monitor.exe",
            "msedgewebview2.exe",
            "worker.exe"
        ]
    );
    let group = model.rows.iter().find(|row| row.group).unwrap();
    model.update(Message::Select(row_key(group)));
    let sorted = Arc::clone(&model.rows);
    model.project_rows(None);
    assert!(Arc::ptr_eq(&sorted, &model.rows));
    model.update(Message::Expand);
    model.project_rows(None);
    assert_eq!(model.rows.len(), sorted.len() + 2);
    assert_eq!(model.rows.iter().filter(|row| row.child).count(), 2);
    model.update(Message::Expand);
    model.project_rows(None);
    assert_eq!(*model.rows, *sorted);

    let rows = Arc::clone(&model.rows);
    let revision = model.revision;
    snapshot.display = DisplaySettings::new(
        snapshot.display.items().to_vec(),
        NetworkUnit::Mibibytes,
        snapshot.display.memory_unit(),
        snapshot.display.refresh_ms(),
    )
    .unwrap();
    model.receive_view(&snapshot);
    model.project_rows(None);
    assert_eq!(model.revision, revision + 1);
    assert!(Arc::ptr_eq(&rows, &model.rows));
}

#[test]
fn confirmed_exit_survives_repeated_and_new_publications_without_changing_traffic() {
    let mut snapshot = snapshot();
    let mut model = open_details(&snapshot);
    let group = model.rows.iter().find(|row| row.group).unwrap();
    model.update(Message::Select(row_key(group)));
    model.update(Message::Expand);
    model.project_rows(None);
    let before = model.rows.iter().find(|row| row.child).unwrap().clone();
    let identity = before.identity.clone().unwrap();
    let source = Arc::clone(&snapshot.process.as_ref().unwrap().details);

    model.confirm_exit(&identity);
    model.project_rows(None);
    let after = model
        .rows
        .iter()
        .find(|row| row.identity.as_ref() == Some(&identity))
        .unwrap();
    assert_eq!(after.upload_rate, Some(0.0));
    assert_eq!(after.download_rate, Some(0.0));
    assert_eq!(after.upload_total, before.upload_total);
    assert_eq!(after.download_total, before.download_total);
    assert!(!after.active);
    assert!(after.connection_count.is_none());
    assert!(model.activity.connection_details(&identity).is_none());
    assert!(!source.is_exited(&identity));

    let exited = Arc::clone(&model.rows);
    model.receive_view(&snapshot);
    model.project_rows(None);
    assert!(Arc::ptr_eq(&exited, &model.rows));
    let view = Arc::make_mut(snapshot.process.as_mut().unwrap());
    view.details = Arc::new((*view.details).clone());
    view.revision += 1;
    model.receive_view(&snapshot);
    model.project_rows(None);
    assert!(model.activity.is_exited(&identity));
    assert_eq!(*model.rows, *exited);

    let view = Arc::make_mut(snapshot.process.as_mut().unwrap());
    view.details = Arc::new(ProcessDetailsModel::default());
    model.receive_view(&snapshot);
    model.project_rows(None);
    assert!(!model.activity.is_exited(&identity));
    assert_eq!(*model.rows, [] as [ProcessDetailsRow; 0]);
}

#[test]
fn independent_history_publications_refresh_imports_rates_and_date_boundaries() {
    let snapshot = snapshot();
    let mut model = open_details(&snapshot);
    let row = model.rows[0].clone();
    model.update(Message::Range(Some(1)));
    let (sort, descending) = model.sort();
    let history = Arc::new(ProcessHistoryView {
        revision: 1,
        range: HistoryRange::Today,
        sort,
        descending,
        rows: vec![row],
        error: None,
        windows_error: None,
    });
    assert!(model.project_rows(Some(&history)));
    let first = Arc::clone(&model.rows);
    assert!(model.project_rows(Some(&history)));
    assert!(Arc::ptr_eq(&first, &model.rows));

    let mut imported = (*history).clone();
    imported.revision += 1;
    imported.rows[0].upload_total += 123;
    let imported = Arc::new(imported);
    assert!(model.project_rows(Some(&imported)));
    assert_eq!(model.rows[0].upload_total, first[0].upload_total + 123);
    let mut later = (*imported).clone();
    later.revision += 1;
    later.rows[0].upload_rate = Some(0.5);
    let later = Arc::new(later);
    assert!(model.project_rows(Some(&later)));
    assert_eq!(model.rows[0].upload_rate, Some(0.5));

    let mut midnight = (*later).clone();
    midnight.revision += 1;
    midnight.rows.clear();
    let midnight = Arc::new(midnight);
    assert!(model.project_rows(Some(&midnight)));
    assert_eq!(*model.rows, [] as [ProcessDetailsRow; 0]);
    model.update(Message::Range(Some(2)));
    assert!(
        !model.project_rows(Some(&later)),
        "the previous range must keep query retry pending"
    );
    assert_eq!(*model.rows, [] as [ProcessDetailsRow; 0]);
    let mut yesterday = (*later).clone();
    yesterday.range = HistoryRange::Yesterday;
    assert!(
        model.project_rows(Some(&Arc::new(yesterday))),
        "a matching publication acknowledges the query"
    );
    assert_eq!(model.rows[0].upload_rate, Some(0.5));
}
