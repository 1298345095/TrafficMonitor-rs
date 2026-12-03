use super::{Snapshot, SnapshotInputs};
use std::sync::Arc;
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::FloatingSettings,
    history::{HistorySnapshot, LocalDate, MeasuredTraffic},
    monitor::{
        BaseSnapshot, DiskDevice, DiskSnapshot, GpuDevice, GpuSnapshot, MemoryReading, NetworkRate,
        NetworkSelection, Reading,
    },
    process_details::ProcessDetailsModel,
    process_monitor::{ProcessMonitorView, ProcessRefreshStatus},
    process_ranking::{ProcessRanking, ProcessRankingSettings, RankingColorMode},
    taskbar_target::TaskbarTargetPreference,
};

fn process(revision: u64) -> Arc<ProcessMonitorView> {
    Arc::new(ProcessMonitorView {
        revision,
        text: String::new(),
        operation: "test",
        windows_error: None,
        tcp: None,
        requested: false,
        details: Arc::new(ProcessDetailsModel::default()),
        ranking: Arc::new(ProcessRanking::default()),
        refresh: ProcessRefreshStatus {
            settings: None,
            effective_ms: None,
            error: None,
            lost_intervals: 0,
        },
    })
}

fn base() -> BaseSnapshot {
    BaseSnapshot {
        interface_session_traffic: Vec::new(),
        measured_traffic: Some(MeasuredTraffic {
            sequence: 1,
            download_bytes: 100,
            upload_bytes: 50,
        }),
        network: Reading::Available(NetworkRate {
            download_bytes_per_second: 100.0,
            upload_bytes_per_second: 50.0,
        }),
        cpu_percent: Reading::Available(10.0),
        gpu: GpuSnapshot {
            devices: vec![GpuDevice {
                id: "adapter-a".into(),
                key: "gpu-model".into(),
                name: "GPU".into(),
            }],
            percent: Reading::Available(20.0),
            ..GpuSnapshot::default()
        },
        disk: DiskSnapshot {
            devices: vec![DiskDevice {
                instance: "0 C:".into(),
                key: Some("disk-a".into()),
                identity_error: None,
            }],
            percent: Reading::Available(30.0),
            ..DiskSnapshot::default()
        },
        cpu_frequency_ghz: Reading::Available(3.5),
        memory: MemoryReading::Available {
            used_bytes: 50,
            total_bytes: 100,
        },
        interfaces: Vec::new(),
        selection: NetworkSelection::Automatic,
        effective_interfaces: Vec::new(),
        interval: Some(std::time::Duration::from_secs(1)),
    }
}

fn source() -> Snapshot {
    Snapshot {
        local_date: LocalDate::new(2026, 12, 3).unwrap(),
        display: DisplaySettings::default(),
        silent_startup: true,
        root: None,
        monitor: None,
        base: Some(Arc::new(base())),
        history: Some(Arc::new(HistorySnapshot {
            rows: Vec::new(),
            status: "ready".into(),
            error: None,
        })),
        geo: None,
        geo_enabled: false,
        geo_database_revision: 0,
        diagnostics: String::new(),
        process: Some(process(1)),
        process_settings: None,
        process_theme: RankingColorMode::System,
        ranking_settings: ProcessRankingSettings::default(),
        floating: FloatingSettings::default(),
        metrics: Vec::new(),
        networks: vec![(NetworkSelection::Automatic, "Automatic".into())],
        network: NetworkSelection::Automatic,
        gpus: Vec::new().into(),
        disks: Vec::new().into(),
        collection: false,
        debug: false,
        gpu_session: None,
        taskbars: vec![(TaskbarTargetPreference::Primary, "Primary".into())],
    }
}

fn inputs(snapshot: &Snapshot) -> SnapshotInputs<'_> {
    SnapshotInputs {
        local_date: snapshot.local_date,
        display: &snapshot.display,
        silent_startup: snapshot.silent_startup,
        base: snapshot.base.as_deref(),
        history: snapshot.history.clone(),
        process: snapshot.process.clone(),
        process_settings: snapshot.process_settings.as_ref(),
        ranking_settings: &snapshot.ranking_settings,
        geo: snapshot.geo.as_ref(),
        geo_enabled: snapshot.geo_enabled,
        geo_database_revision: snapshot.geo_database_revision,
        floating: snapshot.floating.clone(),
        networks: &snapshot.networks,
        taskbars: &snapshot.taskbars,
        collection: snapshot.collection,
        debug: snapshot.debug,
        gpu_session: snapshot.gpu_session.clone(),
    }
}

fn project(source: &Snapshot, previous: Option<&Snapshot>) -> Snapshot {
    inputs(source).into_snapshot(previous, None, None, "session diagnostics".into())
}

#[test]
fn unchanged_state_needs_no_new_publication() {
    let source = source();
    let published = project(&source, None);
    assert!(inputs(&source).matches(&published));
    assert!(inputs(&source.clone()).matches(&published));
}

#[test]
fn independent_metrics_and_expiry_publish_without_a_new_base_interval() {
    let original = source();
    let published = project(&original, None);
    let interval = original.base.as_ref().unwrap().measured_traffic;
    for metric in 0..3 {
        let mut changed = original.clone();
        let base = Arc::make_mut(changed.base.as_mut().unwrap());
        match metric {
            0 => base.gpu.percent = Reading::Available(80.0),
            1 => base.disk.percent = Reading::Available(90.0),
            _ => {
                base.network = Reading::Unavailable("sampling interrupted".into());
                base.memory = MemoryReading::Unavailable { error_code: 1460 };
            }
        }
        assert_eq!(base.measured_traffic, interval);
        assert!(!inputs(&changed).matches(&published));
        let next = project(&changed, Some(&published));
        assert_eq!(next.base.as_deref(), changed.base.as_deref());
        assert!(Arc::ptr_eq(&published.gpus, &next.gpus));
        assert!(Arc::ptr_eq(&published.disks, &next.disks));
    }
}

#[test]
fn history_import_and_process_publications_reuse_unchanged_base() {
    let mut source = source();
    let published = project(&source, None);
    source.history = Some(Arc::new(HistorySnapshot {
        rows: Vec::new(),
        status: "import completed".into(),
        error: None,
    }));
    assert!(!inputs(&source).matches(&published));
    let imported = project(&source, Some(&published));
    assert!(Arc::ptr_eq(
        published.base.as_ref().unwrap(),
        imported.base.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        source.history.as_ref().unwrap(),
        imported.history.as_ref().unwrap()
    ));
    source.process = Some(process(2));
    assert!(!inputs(&source).matches(&imported));
    let next = project(&source, Some(&imported));
    assert!(Arc::ptr_eq(
        imported.base.as_ref().unwrap(),
        next.base.as_ref().unwrap()
    ));
    assert_eq!(next.process.as_ref().unwrap().revision, 2);
}

#[test]
fn midnight_theme_settings_and_database_installation_invalidate_publication() {
    let original = source();
    let published = project(&original, None);
    let mut changed = original.clone();
    changed.local_date = LocalDate::new(2026, 12, 4).unwrap();
    assert!(!inputs(&changed).matches(&published));
    changed = original.clone();
    changed.ranking_settings.color_mode = RankingColorMode::Dark;
    assert!(!inputs(&changed).matches(&published));
    assert_eq!(
        project(&changed, Some(&published)).process_theme,
        RankingColorMode::Dark
    );
    changed = original.clone();
    changed.silent_startup = false;
    assert!(!inputs(&changed).matches(&published));
    changed = original;
    changed.geo_database_revision = 1;
    assert!(!inputs(&changed).matches(&published));
}

#[test]
fn device_choice_cache_rebuilds_when_duplicate_adapter_identity_changes() {
    let mut source = source();
    Arc::make_mut(source.base.as_mut().unwrap())
        .gpu
        .devices
        .push(GpuDevice {
            id: "adapter-b".into(),
            key: "gpu-model".into(),
            name: "GPU".into(),
        });
    let published = project(&source, None);
    assert_eq!(published.gpus[1].session.as_deref(), Some("adapter-a"));
    assert_eq!(published.gpus[2].session.as_deref(), Some("adapter-b"));
    Arc::make_mut(source.base.as_mut().unwrap())
        .gpu
        .devices
        .pop();
    assert!(!inputs(&source).matches(&published));
    let next = project(&source, Some(&published));
    assert!(!Arc::ptr_eq(&published.gpus, &next.gpus));
    assert!(Arc::ptr_eq(&published.disks, &next.disks));
    assert_eq!(next.gpus.len(), 2);
    assert_eq!(next.gpus[1].session, None);
}
