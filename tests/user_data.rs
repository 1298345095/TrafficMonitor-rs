use std::{fs, path::PathBuf};
use traffic_monitor_rs::user_data::{RunLog, UserData};

#[test]
fn desktop_uses_independent_local_user_data_and_records_one_run() {
    let data = UserData::open().expect("current user can create app data");
    let expected = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Windows local app data"))
        .join("TrafficMonitor-rs");
    assert_eq!(data.root(), expected);

    let isolated = UserData::open_at(
        std::env::temp_dir().join(format!("traffic-monitor-user-data-{}", std::process::id())),
    )
    .unwrap();
    let mut run = RunLog::start(&isolated).expect("current user can write startup log");
    let run_id = run.run_id().to_owned();
    let log_path = run.path().to_owned();
    run.normal_exit().expect("normal exit can be recorded");

    let text = fs::read_to_string(&log_path).expect("run record is accessible");
    assert!(text.contains("event=start"));
    assert!(text.contains("event=normal_exit"));
    assert!(
        text.lines()
            .filter(|line| line.contains(&format!("run_id={run_id}")))
            .count()
            >= 2
    );
    assert!(log_path.starts_with(isolated.root().join("logs")));
    drop(run);
    fs::remove_dir_all(isolated.root()).expect("remove this test's diagnostic records");
}
