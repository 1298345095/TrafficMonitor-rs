use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};
use traffic_monitor_rs::updates::{UpdateStatus, check_release};

// Fixture requests are local and deterministic; real proxy behavior is covered separately
// in update_proxy.rs. Never mutate this parallel test process's environment.
fn run_in_direct_child(name: &str) -> bool {
    if std::env::var("TRAFFICMONITOR_DIRECT_TEST").as_deref() == Ok(name) {
        return false;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    for variable in [
        "ALL_PROXY",
        "all_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        child.env_remove(variable);
    }
    let output = child
        .args(["--exact", name, "--nocapture"])
        .env("TRAFFICMONITOR_DIRECT_TEST", name)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

fn release_server(body: impl Into<String>) -> String {
    let body = body.into();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/release", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 4096];
        let _ = stream.read(&mut request).unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    url
}

#[test]
fn configured_rust_release_reports_new_version_numerically() {
    if run_in_direct_child("configured_rust_release_reports_new_version_numerically") {
        return;
    }
    let source = release_server(r#"{"project":"TrafficMonitor-rs","version":"0.10.0"}"#);
    assert_eq!(
        check_release(Some(&source), "0.9.0"),
        UpdateStatus::NewVersion {
            version: "0.10.0".into()
        }
    );
}

#[test]
fn build_metadata_does_not_make_the_same_version_an_update() {
    if run_in_direct_child("build_metadata_does_not_make_the_same_version_an_update") {
        return;
    }
    let source = release_server(r#"{"project":"TrafficMonitor-rs","version":"1.0.0+zzz"}"#);
    assert_eq!(
        check_release(Some(&source), "1.0.0+aaa"),
        UpdateStatus::Latest
    );
}

#[test]
fn saving_preferences_replaces_the_previous_settings_and_preserves_neighboring_files() {
    use traffic_monitor_rs::updates::UpdateSettings;

    let directory = tempfile::tempdir().unwrap();
    let neighbor = directory.path().join("updates.json.tmp");
    std::fs::write(&neighbor, b"unrelated data").unwrap();
    UpdateSettings::default().save(directory.path()).unwrap();
    let updated = UpdateSettings {
        check_at_startup: false,
        source: "https://example.test/release".into(),
    };
    updated.save(directory.path()).unwrap();

    assert_eq!(UpdateSettings::load(directory.path()).unwrap(), updated);
    assert_eq!(std::fs::read(neighbor).unwrap(), b"unrelated data");
}

#[test]
fn saved_disabled_startup_check_does_not_contact_configured_source() {
    use traffic_monitor_rs::updates::{UpdateCheck, UpdateSettings};
    let directory = std::env::temp_dir().join(format!("tm-rs-update-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let settings = UpdateSettings {
        check_at_startup: false,
        source: format!("http://{}/release", listener.local_addr().unwrap()),
    };
    settings.save(&directory).unwrap();
    let loaded = UpdateSettings::load(&directory).unwrap();
    assert_eq!(loaded, settings);
    let check = UpdateCheck::at_startup(&loaded);
    assert!(check.is_none());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    std::fs::remove_file(directory.join("updates.json")).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn missing_source_is_distinct_from_unreachable_or_invalid_release() {
    if run_in_direct_child("missing_source_is_distinct_from_unreachable_or_invalid_release") {
        return;
    }
    assert_eq!(
        check_release(None, "0.1.0"),
        UpdateStatus::SourceUnconfigured
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let unavailable = format!("http://{}/release", listener.local_addr().unwrap());
    drop(listener);
    assert!(matches!(
        check_release(Some(&unavailable), "0.1.0"),
        UpdateStatus::Unavailable { .. }
    ));
    for body in [
        r#"{"project":"TrafficMonitor","version":"9.0.0"}"#,
        r#"{"project":"TrafficMonitor-rs","version":null}"#,
        "invalid response",
    ] {
        let source = release_server(body);
        assert!(matches!(
            check_release(Some(&source), "0.1.0"),
            UpdateStatus::Unavailable { .. }
        ));
    }
}

#[test]
fn release_precedence_handles_current_newer_and_prerelease_versions() {
    if run_in_direct_child("release_precedence_handles_current_newer_and_prerelease_versions") {
        return;
    }
    for (released, current, newer) in [
        ("0.1.0", "0.1.0", false),
        ("0.1.0", "0.2.0", false),
        ("1.0.0-rc.1", "1.0.0", false),
        ("1.0.0", "1.0.0-rc.1", true),
    ] {
        let body = format!(r#"{{"project":"TrafficMonitor-rs","version":"{released}"}}"#);
        let source = release_server(body);
        assert_eq!(
            matches!(
                check_release(Some(&source), current),
                UpdateStatus::NewVersion { .. }
            ),
            newer
        );
    }
}

#[test]
fn pending_network_check_never_blocks_poll_or_drop() {
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    use traffic_monitor_rs::updates::UpdateCheck;
    if run_in_direct_child("pending_network_check_never_blocks_poll_or_drop") {
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let source = format!("http://{}/release", listener.local_addr().unwrap());
    let (accepted, connected) = mpsc::channel();
    let (release, hold) = mpsc::channel();
    let server = thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        accepted.send(()).unwrap();
        let _ = hold.recv_timeout(Duration::from_secs(5));
    });
    let check = UpdateCheck::start(source);
    connected.recv_timeout(Duration::from_secs(3)).unwrap();
    let start = Instant::now();
    assert_eq!(check.poll(), None);
    drop(check);
    assert!(start.elapsed() < Duration::from_millis(100));
    release.send(()).unwrap();
    server.join().unwrap();
}
