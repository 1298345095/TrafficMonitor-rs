use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use traffic_monitor_rs::updates::{UpdateStatus, check_release};

struct Fixture {
    url: String,
    contacted: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Fixture {
    fn start(reject: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let contacted = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_contacted = Arc::clone(&contacted);
        let worker_stop = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !worker_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        worker_contacted.store(true, Ordering::Relaxed);
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut request = [0; 4096];
                        let _ = stream.read(&mut request).unwrap();
                        let status = if reject {
                            "503 Service Unavailable"
                        } else {
                            "200 OK"
                        };
                        let body = r#"{"project":"TrafficMonitor-rs","version":"0.10.0"}"#;
                        write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                }
            }
        });
        Self {
            url,
            contacted,
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn check_in_child(no_proxy: &str, bypass: bool) {
    let source = Fixture::start(false);
    let proxy = Fixture::start(true);
    let mut command = Command::new(std::env::current_exe().unwrap());
    // Each child has a deterministic environment; parallel tests never mutate the parent.
    for name in [
        "ALL_PROXY",
        "all_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        command.env_remove(name);
    }
    let output = command
        .args(["--exact", "proxy_environment_child", "--nocapture"])
        .env("HTTP_PROXY", &proxy.url)
        .env("HTTPS_PROXY", &proxy.url)
        .env("NO_PROXY", no_proxy)
        .env("TRAFFICMONITOR_TEST_RELEASE_SOURCE", &source.url)
        .env(
            "TRAFFICMONITOR_TEST_PROXY_BYPASS",
            if bypass { "yes" } else { "no" },
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(source.contacted.load(Ordering::Relaxed), bypass);
    assert_eq!(proxy.contacted.load(Ordering::Relaxed), !bypass);
}

#[test]
fn explicit_no_proxy_reaches_configured_loopback_release_directly() {
    check_in_child("localhost,127.0.0.1,::1", true);
}

#[test]
fn nonexcluded_release_still_uses_configured_proxy() {
    check_in_child("unrelated.invalid", false);
}

#[test]
fn proxy_environment_child() {
    let Ok(source) = std::env::var("TRAFFICMONITOR_TEST_RELEASE_SOURCE") else {
        return;
    };
    let status = check_release(Some(&source), "0.1.0");
    if std::env::var("TRAFFICMONITOR_TEST_PROXY_BYPASS").unwrap() == "yes" {
        assert_eq!(
            status,
            UpdateStatus::NewVersion {
                version: "0.10.0".into()
            }
        );
    } else {
        assert!(
            matches!(status, UpdateStatus::Unavailable { .. }),
            "{status:?}"
        );
    }
}
