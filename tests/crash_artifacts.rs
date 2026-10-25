use std::{fs, path::PathBuf, process::Command};
use traffic_monitor_rs::crashes::{CrashConfig, install};

#[test]
fn native_exception_artifact_preserves_fault_code_and_thread() {
    let root = std::env::temp_dir().join(format!("tm-native-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let result = probe("native", &root);
    assert!(!result.status.success());
    let bundles = bundles(&root);
    assert_eq!(bundles.len(), 1);
    let record = fs::read_to_string(bundles[0].join("event.txt")).unwrap();
    assert!(record.contains("kind=native_exception\n"), "{record}");
    assert!(record.contains("exception_code=0xe0420001\n"), "{record}");
    let dump = fs::read(dump_path(&root, &bundles[0])).unwrap();
    let u32_at = |i| u32::from_le_bytes(dump[i..i + 4].try_into().unwrap());
    let count = u32_at(8) as usize;
    let directory = u32_at(12) as usize;
    let exception = (0..count)
        .map(|i| directory + i * 12)
        .find(|&i| u32_at(i) == 6)
        .unwrap();
    let offset = u32_at(exception + 8) as usize;
    assert_eq!(u32_at(offset + 8), 0xE042_0001);
    assert!(record.contains(&format!("tid={}\n", u32_at(offset))));
    let context_offset = u32_at(offset + 164) as usize;
    assert_eq!(
        u32_at(context_offset + 48) & 0x40,
        0,
        "fixed CONTEXT must not advertise an uncopied XSTATE extension"
    );
    fs::remove_dir_all(root).unwrap();
}

fn probe(mode: &str, root: &std::path::Path) -> std::process::Output {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_probe", "--ignored", "--nocapture"])
        .env("CRASH_PROBE_MODE", mode)
        .env("CRASH_PROBE_ROOT", root)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("owned crash probe timed out");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn subsequent_runs_preserve_artifacts_and_retention_removes_whole_old_events() {
    let root = std::env::temp_dir().join(format!("tm-retention-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    assert!(!probe("panic", &root).status.success());
    let original = bundles(&root).pop().unwrap();
    let original_text = fs::read(original.join("event.txt")).unwrap();
    let original_dump = fs::read(dump_path(&root, &original)).unwrap();
    assert!(probe("normal", &root).status.success());
    assert!(!probe("panic", &root).status.success());
    assert_eq!(bundles(&root).len(), 2);
    assert_eq!(fs::read(original.join("event.txt")).unwrap(), original_text);
    assert_eq!(
        fs::read(dump_path(&root, &original)).unwrap(),
        original_dump
    );
    fs::write(root.join("unrelated.txt"), "keep me").unwrap();
    assert!(probe("caught", &root).status.success());
    assert_eq!(bundles(&root).len(), 2);
    assert_eq!(fs::read_dir(root.join("dumps")).unwrap().count(), 2);
    assert!(!original.exists());
    assert_eq!(
        fs::read_to_string(root.join("unrelated.txt")).unwrap(),
        "keep me"
    );
    for bundle in bundles(&root) {
        let record = fs::read_to_string(bundle.join("event.txt")).unwrap();
        assert!(record.contains("dump_status=written\n"), "{record}");
        assert!(dump_path(&root, &bundle).is_file());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn healthy_startup_marks_interrupted_and_missing_dumps_explicitly() {
    let root = std::env::temp_dir().join(format!("tm-incomplete-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    assert!(!probe("panic", &root).status.success());
    let bundle = bundles(&root).pop().unwrap();
    let record_path = bundle.join("event.txt");
    let complete = fs::read_to_string(&record_path).unwrap();
    fs::write(&record_path, complete.replace("dump_status=written\n", "")).unwrap();
    assert!(probe("normal", &root).status.success());
    assert!(
        fs::read_to_string(&record_path)
            .unwrap()
            .contains("dump_status=incomplete\n")
    );
    fs::write(&record_path, complete).unwrap();
    fs::remove_file(dump_path(&root, &bundle)).unwrap();
    assert!(probe("normal", &root).status.success());
    assert!(
        fs::read_to_string(&record_path)
            .unwrap()
            .contains("dump_status=missing\n")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn panic_artifact_identifies_run_build_and_successful_dump() {
    let root = std::env::temp_dir().join(format!("tm-crash-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let result = probe("panic", &root);
    assert!(!result.status.success());
    let bundles = bundles(&root);
    assert_eq!(bundles.len(), 1);
    let record = fs::read_to_string(bundles[0].join("event.txt")).unwrap();
    assert!(record.contains("kind=rust_panic\n"), "{record}");
    assert!(record.contains("run_id=controlled-run\n"), "{record}");
    assert!(record.contains("ticket07 controlled panic"), "{record}");
    assert!(record.contains("dump_status=written\n"), "{record}");
    assert!(record.contains(traffic_monitor_rs::diagnostics::BUILD_ID));
    assert_eq!(
        &fs::read(dump_path(&root, &bundles[0])).unwrap()[..4],
        b"MDMP"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn service_panic_links_machine_log_and_dump_without_desktop_user_data() {
    let root = std::env::temp_dir().join(format!("tm-service-crash-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let result = probe("service-panic", &root);
    assert!(!result.status.success());
    let crash_root = root.join("crashes");
    let events = bundles(&crash_root);
    assert_eq!(events.len(), 1);
    let record = fs::read_to_string(events[0].join("event.txt")).unwrap();
    assert!(record.contains("role=service\n"), "{record}");
    assert!(record.contains("dump_status=written\n"), "{record}");
    let run_id = record
        .lines()
        .find_map(|line| line.strip_prefix("run_id="))
        .unwrap();
    // Accept both historical evidence and tracing-backed current-file names.
    let log_path = [
        format!("service-{run_id}_rCURRENT.log"),
        format!("service-{run_id}.log"),
    ]
    .into_iter()
    .map(|name| root.join("logs").join(name))
    .find(|path| path.is_file())
    .expect("correlated current log exists");
    let log = fs::read_to_string(&log_path).unwrap();
    assert!(log.contains("module=service operation=start"));
    assert!(record.contains(&format!("log_path={log_path:?}")));
    assert_eq!(
        &fs::read(dump_path(&crash_root, &events[0])).unwrap()[..4],
        b"MDMP"
    );
    assert!(!root.join("settings.json").exists());
    fs::remove_dir_all(root).unwrap();
}

fn bundles(root: &std::path::Path) -> Vec<PathBuf> {
    fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("event.txt").is_file())
        .collect()
}

fn dump_path(root: &std::path::Path, bundle: &std::path::Path) -> PathBuf {
    root.join("dumps")
        .join(bundle.file_name().unwrap())
        .with_extension("dmp")
}

#[test]
fn dump_destination_failure_is_recorded_without_claiming_success() {
    let root = std::env::temp_dir().join(format!("tm-dump-failure-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let result = probe("dump-failure", &root);
    assert!(!result.status.success());
    let bundles = bundles(&root);
    assert_eq!(bundles.len(), 1);
    let record = fs::read_to_string(bundles[0].join("event.txt")).unwrap();
    assert!(record.contains("dump_status=failed\n"), "{record}");
    assert!(record.contains("failure_stage=create\n"), "{record}");
    assert!(record.contains("os_error=Some("), "{record}");
    assert!(!record.contains("dump_status=written\n"), "{record}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "only launched in a disposable child by the artifact tests"]
#[allow(
    clippy::manual_assert,
    reason = "deliberate panic! injection, not a failed validation assertion"
)]
fn crash_probe() {
    let Some(mode) = std::env::var_os("CRASH_PROBE_MODE") else {
        return;
    };
    let root = PathBuf::from(std::env::var_os("CRASH_PROBE_ROOT").unwrap());
    if mode == "service-panic" {
        let log = traffic_monitor_rs::diagnostics::RunLog::start_service(&root).unwrap();
        install(CrashConfig::new(
            root.join("crashes"),
            "service",
            log.run_id(),
            log.path().to_owned(),
        ))
        .unwrap();
        panic!("ticket08 controlled service-role panic");
    }
    let mut config = CrashConfig::new(
        root.clone(),
        "desktop",
        "controlled-run",
        PathBuf::from("controlled.log"),
    );
    if mode == "caught" {
        config.max_events = 2;
    }
    install(config).unwrap();
    if mode == "caught" {
        for index in 0..4 {
            let _ = std::panic::catch_unwind(|| panic!("controlled caught panic {index}"));
        }
    }
    if mode == "dump-failure" {
        fs::remove_dir(root.join("dumps")).unwrap();
        fs::write(
            root.join("dumps"),
            "controlled obstruction of only dump destination",
        )
        .unwrap();
        panic!("ticket07 dump failure panic");
    }
    if mode == "native" {
        // SAFETY: controlled noncontinuable software exception in this disposable child only.
        #[allow(unsafe_code)]
        unsafe {
            use windows::Win32::System::Diagnostics::Debug::{
                RaiseException, SEM_NOGPFAULTERRORBOX, SetErrorMode,
            };
            SetErrorMode(SEM_NOGPFAULTERRORBOX);
            RaiseException(0xE042_0001, 1, None);
        }
    }
    if mode == "panic" {
        panic!("ticket07 controlled panic");
    }
}
