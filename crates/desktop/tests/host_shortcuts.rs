#[path = "../src/test_support.rs"]
mod test_support;

use std::{fs, path::PathBuf};
use traffic_monitor_rs::host_shortcuts::{Action, Host};
use traffic_monitor_rs::{
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    host_shortcuts::{ShortcutChoice, ShortcutStore},
    user_data::UserData,
};

fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tm-shortcuts-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn floating_projection_preserves_all_item_order_and_allows_empty_compact_rows() {
    use traffic_monitor_rs::{
        display_settings::{
            DisplaySettings, MemoryUnit, MonitorItem, NativeTaskbarPosition, NetworkUnit,
        },
        host_shortcuts::floating_content,
        process_ranking::ProcessRanking,
    };
    let settings = DisplaySettings::new(
        MonitorItem::ALL.to_vec(),
        NetworkUnit::AutomaticBits,
        MemoryUnit::Gibibytes,
        500,
    )
    .unwrap()
    .with_native_taskbar_position(NativeTaskbarPosition::BeforeNotificationArea);
    let original = settings.clone();
    let ranking = ProcessRanking::default();
    let mut expected: Vec<_> = MonitorItem::ALL
        .into_iter()
        .filter(|item| !matches!(item, MonitorItem::Cpu | MonitorItem::Memory))
        .collect();
    for large in [false, true] {
        if large {
            expected.extend([MonitorItem::Cpu, MonitorItem::Memory]);
        }
        let content = floating_content(&settings, None, &ranking, true, large);
        assert_eq!(
            content
                .items()
                .iter()
                .map(|row| row.item)
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            content.native_taskbar_position(),
            settings.native_taskbar_position()
        );
        assert_eq!(content.lines().len(), expected.len());
        assert_eq!(content.width_hints().len(), expected.len());
    }
    assert_eq!(settings, original);

    let resource_only = settings
        .with_items(vec![MonitorItem::Memory, MonitorItem::Cpu])
        .unwrap();
    let compact = floating_content(&resource_only, None, &ranking, true, false);
    assert_eq!(compact.items(), []);
    assert_eq!(compact.lines(), [] as [String; 0]);
    assert_eq!(compact.width_hints(), [] as [String; 0]);
    assert_eq!(
        resource_only.items(),
        &[MonitorItem::Memory, MonitorItem::Cpu]
    );
}

#[test]
fn pinned_host_choices_keep_the_distinct_none_ordinals() {
    assert_eq!(
        Host::Floating.choices(),
        &[
            Action::Connection,
            Action::History,
            Action::MoreInfo,
            Action::Settings,
            Action::TaskManager,
            Action::Program,
            Action::Skin,
            Action::None
        ]
    );
    assert_eq!(
        Host::Taskbar.choices(),
        &[
            Action::Connection,
            Action::History,
            Action::MoreInfo,
            Action::Settings,
            Action::TaskManager,
            Action::Program,
            Action::None
        ]
    );
    assert_eq!(Host::Floating.from_legacy("6"), Some(Action::Skin));
    assert_eq!(Host::Taskbar.from_legacy("6"), Some(Action::None));
    assert_eq!(Host::Taskbar.from_legacy("7"), None);
    assert_eq!(ShortcutChoice::default().action, Action::Connection);
}

#[test]
fn explicit_dispatch_maps_each_pinned_action_once_and_rejects_taskbar_skin() {
    use traffic_monitor_rs::host_shortcuts::{ExistingWindow, ShortcutTargets, dispatch};
    #[derive(Default)]
    struct Targets(Vec<String>);
    impl ShortcutTargets for Targets {
        fn open(&mut self, target: ExistingWindow) {
            self.0.push(format!("open:{target:?}"));
        }
        fn more_info(&mut self, host: Host) {
            self.0.push(format!("more:{host:?}"));
        }
        fn task_manager(&mut self) {
            self.0.push("task-manager".into());
        }
        fn program(&mut self, path: &std::path::Path) {
            self.0.push(format!("program:{}", path.display()));
        }
    }
    for host in Host::ALL {
        for (action, expected) in [
            (Action::Connection, "open:Connection"),
            (Action::History, "open:History"),
            (Action::Settings, "open:Settings"),
            (Action::TaskManager, "task-manager"),
            (Action::Program, "program:C:\\owned.exe"),
        ] {
            let mut targets = Targets::default();
            dispatch(
                host,
                &ShortcutChoice {
                    action,
                    program: "C:\\owned.exe".into(),
                },
                &mut targets,
            )
            .unwrap();
            assert_eq!(targets.0, vec![expected]);
        }
        let mut targets = Targets::default();
        dispatch(
            host,
            &ShortcutChoice {
                action: Action::MoreInfo,
                program: PathBuf::new(),
            },
            &mut targets,
        )
        .unwrap();
        assert_eq!(targets.0, vec![format!("more:{host:?}")]);
        targets.0.clear();
        dispatch(
            host,
            &ShortcutChoice {
                action: Action::None,
                program: PathBuf::new(),
            },
            &mut targets,
        )
        .unwrap();
        assert_eq!(targets.0, [] as [std::string::String; 0]);
    }
    let mut targets = Targets::default();
    let choice = ShortcutChoice {
        action: Action::Skin,
        program: PathBuf::new(),
    };
    dispatch(Host::Floating, &choice, &mut targets).unwrap();
    assert_eq!(targets.0, vec!["open:Skin"]);
    targets.0.clear();
    assert!(dispatch(Host::Taskbar, &choice, &mut targets).is_err());
    assert_eq!(targets.0, [] as [std::string::String; 0]);
}

#[test]
fn more_info_changes_cpu_memory_without_losing_process_rows_or_device_choices() {
    use traffic_monitor_rs::display_settings::{DisplaySettings, MonitorItem};
    let original = DisplaySettings::default()
        .with_items(vec![
            MonitorItem::Upload,
            MonitorItem::ProcessUpload,
            MonitorItem::Cpu,
            MonitorItem::Memory,
        ])
        .unwrap()
        .with_gpu_device(Some("gpu-key".into()))
        .with_disk_device(Some("disk-key".into()));
    let compact = traffic_monitor_rs::host_shortcuts::toggle_taskbar_more_info(&original).unwrap();
    assert_eq!(
        compact.items(),
        &[MonitorItem::Upload, MonitorItem::ProcessUpload]
    );
    assert_eq!(compact.gpu_device(), Some("gpu-key"));
    assert_eq!(compact.disk_device(), Some("disk-key"));
    assert_eq!(
        traffic_monitor_rs::host_shortcuts::toggle_taskbar_more_info(&compact).unwrap(),
        original
    );
    assert_eq!(
        traffic_monitor_rs::host_shortcuts::floating_items(&original, false).as_slice(),
        &[MonitorItem::Upload, MonitorItem::ProcessUpload]
    );
    assert_eq!(
        traffic_monitor_rs::host_shortcuts::floating_items(&original, true).as_slice(),
        original.items()
    );
}

#[test]
fn floating_more_info_preserves_the_shared_process_name_and_rate_payload() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MonitorItem},
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
    };
    let settings = DisplaySettings::default()
        .with_items(vec![
            MonitorItem::Upload,
            MonitorItem::ProcessUpload,
            MonitorItem::Cpu,
            MonitorItem::Memory,
        ])
        .unwrap();
    let mut snapshot = ProcessSnapshot::idle();
    snapshot.session_id = 1;
    snapshot.sequence = 1;
    snapshot.interval_ns = 1_000_000_000;
    snapshot.state = CaptureState::Available;
    snapshot.processes.push(ProcessTraffic {
        identity: ProcessIdentity {
            pid: 10,
            started_at_100ns: Some(1),
            name: "owned.exe".into(),
        },
        upload_bytes: 4096,
        download_bytes: 8192,
    });
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&snapshot));
    for large in [false, true] {
        let content = traffic_monitor_rs::host_shortcuts::floating_content(
            &settings, None, &ranking, true, large,
        );
        let process = content
            .items()
            .iter()
            .find(|item| item.item == MonitorItem::ProcessUpload)
            .unwrap();
        assert!(process.label.contains("owned.exe"));
        assert_eq!(process.value, "4.0 KiB/s");
        assert_eq!(
            content
                .items()
                .iter()
                .any(|item| item.item == MonitorItem::Cpu),
            large
        );
        assert_eq!(
            content
                .items()
                .iter()
                .any(|item| item.item == MonitorItem::Memory),
            large
        );
    }
}

#[test]
fn separate_choices_survive_reopen_import_and_retained_activation_without_execution() {
    let root = fixture();
    let data = UserData::open_at(root.join("user")).unwrap();
    let source = root.join("config.ini");
    let bytes = b"[config]\ndouble_click_action=6\ndouble_click_exe=C:\\inert-main.exe\n[task_bar]\ndouble_click_action=6\ndouble_click_exe=C:\\inert-taskbar.exe\n";
    fs::write(&source, bytes).unwrap();
    let imports = HostSettingsStore::new(&data);
    let store = ShortcutStore::new(data.root());
    imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(store.load(Host::Floating).unwrap().action, Action::Skin);
    assert_eq!(store.load(Host::Taskbar).unwrap().action, Action::None);
    assert_eq!(
        store.load(Host::Taskbar).unwrap().program,
        PathBuf::from("C:\\inert-taskbar.exe")
    );
    let native = ShortcutChoice {
        action: Action::History,
        program: "C:\\chosen.exe".into(),
    };
    store.save(Host::Floating, &native).unwrap();
    imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(store.load(Host::Floating).unwrap(), native);
    assert_eq!(fs::read(&source).unwrap(), bytes);
    // Simulate a receipt retained by ticket 16 before shortcuts existed, then delete its source.
    let receipt_path = data.root().join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    for host in Host::ALL {
        receipt.as_object_mut().unwrap().remove(host.baseline());
    }
    fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    fs::remove_file(store.path(Host::Taskbar)).unwrap();
    fs::remove_file(source).unwrap();
    assert!(imports.promote_retained_shortcuts().unwrap());
    assert_eq!(store.load(Host::Floating).unwrap(), native);
    assert_eq!(store.load(Host::Taskbar).unwrap().action, Action::None);
    assert!(!imports.promote_retained_shortcuts().unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn first_import_preserves_native_choices_and_unknown_ordinals_are_retained() {
    let root = fixture();
    let data = UserData::open_at(root.join("user")).unwrap();
    let store = ShortcutStore::new(data.root());
    let native = ShortcutChoice {
        action: Action::History,
        program: PathBuf::new(),
    };
    store.save(Host::Floating, &native).unwrap();
    let source = root.join("config.ini");
    fs::write(
        &source,
        "[config]\ndouble_click_action=4\n[task_bar]\ndouble_click_action=7\n",
    )
    .unwrap();
    let imports = HostSettingsStore::new(&data);
    let outcome = imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(store.load(Host::Floating).unwrap(), native);
    assert_eq!(
        store.load(Host::Taskbar).unwrap().action,
        Action::Connection
    );
    assert!(outcome.summary.contains("未知双击动作序号"));
    assert!(
        imports
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.section == "task_bar"
                && entry.value == "7"
                && entry.status.starts_with("未生效"))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicitly_resaving_the_same_native_choice_still_protects_it_from_reimport() {
    let root = fixture();
    let data = UserData::open_at(root.join("user")).unwrap();
    let source = root.join("config.ini");
    fs::write(&source, "[config]\ndouble_click_action=1\n").unwrap();
    let imports = HostSettingsStore::new(&data);
    imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let store = ShortcutStore::new(data.root());
    let selected = store.load(Host::Floating).unwrap();
    store.save(Host::Floating, &selected).unwrap();
    fs::write(&source, "[config]\ndouble_click_action=4\n").unwrap();
    imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(store.load(Host::Floating).unwrap().action, Action::History);
    imports
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::ReplaceChanges,
        )
        .unwrap();
    assert_eq!(
        store.load(Host::Floating).unwrap().action,
        Action::TaskManager
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_saves_and_invalid_actions_keep_the_independent_committed_choice() {
    let root = fixture();
    let store = ShortcutStore::new(&root);
    let choice = ShortcutChoice {
        action: Action::History,
        program: PathBuf::new(),
    };
    store.save(Host::Floating, &choice).unwrap();
    let blocked = store
        .path(Host::Floating)
        .with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&blocked, "occupied").unwrap();
    let lock = test_support::block_replace(&store.path(Host::Floating));
    assert!(
        store
            .save(Host::Floating, &ShortcutChoice::default())
            .is_err()
    );
    assert_eq!(store.load(Host::Floating).unwrap(), choice);
    assert!(
        store
            .save(
                Host::Taskbar,
                &ShortcutChoice {
                    action: Action::Skin,
                    program: PathBuf::new()
                }
            )
            .is_err()
    );
    assert_eq!(
        store.load(Host::Taskbar).unwrap(),
        ShortcutChoice::default()
    );
    assert!(traffic_monitor_rs::host_shortcuts::launch_program(&root.join("missing.exe")).is_err());
    assert!(
        traffic_monitor_rs::host_shortcuts::launch_program(std::path::Path::new(
            "cmd.exe /c arbitrary"
        ))
        .is_err()
    );
    drop(lock);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_explicit_launch_starts_the_owned_inert_executable_once() {
    let root = fixture();
    let source = root.join("inert.rs");
    let target = root.join("owned inert.exe");
    let marker = root.join("launch-count.txt");
    fs::write(&source, format!("fn main() {{ use std::io::Write; let mut file = std::fs::OpenOptions::new().append(true).create(true).open({:?}).unwrap(); file.write_all(b\"one\\n\").unwrap(); }}", marker.to_string_lossy())).unwrap();
    let compilation = std::process::Command::new("rustc")
        .arg("--edition=2024")
        .arg(&source)
        .arg("-o")
        .arg(&target)
        .output()
        .unwrap();
    assert!(
        compilation.status.success(),
        "{}",
        String::from_utf8_lossy(&compilation.stderr)
    );
    let store = ShortcutStore::new(&root);
    store
        .save(
            Host::Taskbar,
            &ShortcutChoice {
                action: Action::Program,
                program: target.clone(),
            },
        )
        .unwrap();
    let reopened = ShortcutStore::new(&root).load(Host::Taskbar).unwrap();
    assert!(!marker.exists(), "save/load must never start a target");
    let mut child = traffic_monitor_rs::host_shortcuts::launch_program(&reopened.program).unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(fs::read_to_string(marker).unwrap(), "one\n");
    fs::write(root.join("not an application.exe"), "invalid executable").unwrap();
    assert!(
        traffic_monitor_rs::host_shortcuts::launch_program(&root.join("not an application.exe"))
            .is_err()
    );
    fs::remove_dir_all(root).unwrap();
}
