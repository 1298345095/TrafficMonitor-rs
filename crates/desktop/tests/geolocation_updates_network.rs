use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use traffic_monitor_rs::geolocation::{
    GeoCache, GeoDatabase, GeoPaths, GeoResult,
    update::{GeoSources, GeoUpdateManager, GeoUpdateSettings, UpdatePhase},
};

fn xdb(v6: bool, country: &str) -> Vec<u8> {
    let region = format!("{country}|Province|City|Fixture ISP|EX");
    let start = 256 + 524_288 + region.len();
    let width = if v6 { 16 } else { 4 };
    let mut bytes = vec![0; start + width * 2 + 6];
    bytes[..2].copy_from_slice(&3_u16.to_le_bytes());
    bytes[8..12].copy_from_slice(&u32::try_from(start).unwrap().to_le_bytes());
    bytes[12..16].copy_from_slice(&u32::try_from(start).unwrap().to_le_bytes());
    bytes[16..18].copy_from_slice(&(if v6 { 6_u16 } else { 4_u16 }).to_le_bytes());
    bytes[18..20].copy_from_slice(&4_u16.to_le_bytes());
    let prefix = if v6 { 0x2400 } else { 256 };
    let vector = 256 + prefix * 8;
    bytes[vector..vector + 4].copy_from_slice(&u32::try_from(start).unwrap().to_le_bytes());
    bytes[vector + 4..vector + 8].copy_from_slice(&u32::try_from(start).unwrap().to_le_bytes());
    if v6 {
        bytes[start..start + 16]
            .copy_from_slice(&0x2400_0000_0000_0000_0000_0000_0000_0000_u128.to_be_bytes());
        bytes[start + 16..start + 32]
            .copy_from_slice(&0x2400_0000_0000_0000_ffff_ffff_ffff_ffff_u128.to_be_bytes());
    } else {
        bytes[start..start + 4].copy_from_slice(&0x0100_0000_u32.to_le_bytes());
        bytes[start + 4..start + 8].copy_from_slice(&0x0100_00ff_u32.to_le_bytes());
    }
    bytes[start + width * 2..start + width * 2 + 2]
        .copy_from_slice(&u16::try_from(region.len()).unwrap().to_le_bytes());
    bytes[start + width * 2 + 2..start + width * 2 + 6].copy_from_slice(&524_544_u32.to_le_bytes());
    bytes[524_544..start].copy_from_slice(region.as_bytes());
    bytes
}
struct Root(PathBuf);
impl Root {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tm-geodb-net-{name}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn headers(stream: &mut TcpStream) -> String {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") && bytes.len() < 16 * 1024 {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        bytes.push(byte[0]);
    }
    String::from_utf8(bytes).unwrap()
}
struct Server {
    base: String,
    requests: mpsc::Receiver<String>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
enum Mode {
    Origin,
    Connect,
    Socks { username: String, password: String },
}
fn socks(
    stream: &mut TcpStream,
    send: &mpsc::Sender<String>,
    username: &str,
    password: &str,
) -> bool {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut greeting = [0; 2];
    stream.read_exact(&mut greeting).unwrap();
    assert_eq!(greeting[0], 5);
    let mut methods = vec![0; usize::from(greeting[1])];
    stream.read_exact(&mut methods).unwrap();
    assert!(methods.contains(&2));
    stream.write_all(&[5, 2]).unwrap();
    let mut auth = [0; 2];
    stream.read_exact(&mut auth).unwrap();
    assert_eq!(auth[0], 1);
    let mut user = vec![0; usize::from(auth[1])];
    stream.read_exact(&mut user).unwrap();
    let mut length = [0];
    stream.read_exact(&mut length).unwrap();
    let mut pass = vec![0; usize::from(length[0])];
    stream.read_exact(&mut pass).unwrap();
    let user = String::from_utf8(user).unwrap();
    let pass = String::from_utf8(pass).unwrap();
    send.send(serde_json::json!({"kind":"auth", "username":user, "password":pass}).to_string())
        .unwrap();
    let accepted = user == username && pass == password;
    stream.write_all(&[1, u8::from(!accepted)]).unwrap();
    if !accepted {
        return false;
    }
    let mut connect = [0; 4];
    stream.read_exact(&mut connect).unwrap();
    assert_eq!(&connect[..3], &[5, 1, 0]);
    let host = match connect[3] {
        1 => {
            let mut ip = [0; 4];
            stream.read_exact(&mut ip).unwrap();
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => {
            let mut length = [0];
            stream.read_exact(&mut length).unwrap();
            let mut host = vec![0; usize::from(length[0])];
            stream.read_exact(&mut host).unwrap();
            String::from_utf8(host).unwrap()
        }
        value => panic!("unexpected SOCKS address type {value}"),
    };
    let mut port = [0; 2];
    stream.read_exact(&mut port).unwrap();
    send.send(serde_json::json!({"kind":"connect", "atyp":connect[3], "host":host, "port":u16::from_be_bytes(port)}).to_string()).unwrap();
    stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).unwrap();
    true
}
impl Server {
    fn start() -> Self {
        Self::start_mode(Mode::Origin)
    }
    fn connect_proxy() -> Self {
        Self::start_mode(Mode::Connect)
    }
    fn socks_proxy(username: &str, password: &str) -> Self {
        Self::start_mode(Mode::Socks {
            username: username.into(),
            password: password.into(),
        })
    }
    fn start_mode(mode: Mode) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let (send, requests) = mpsc::channel();
        let worker = thread::spawn(move || {
            while !worker_stop.load(Ordering::Acquire) {
                let (mut stream, _) = match listener.accept() {
                    Ok(pair) => pair,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("{error}"),
                };
                if let Mode::Socks { username, password } = &mode
                    && !socks(&mut stream, &send, username, password)
                {
                    continue;
                }
                let mut request = headers(&mut stream);
                if matches!(mode, Mode::Connect) {
                    send.send(request).unwrap();
                    stream
                        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                        .unwrap();
                    request = headers(&mut stream);
                }
                let path = request
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap();
                send.send(path.to_owned()).unwrap();
                let (status, body) = match path {
                    "/v4" | "/cut" => (200, xdb(false, "First")),
                    "/v6" => (200, xdb(true, "First")),
                    "/invalid" => (200, vec![0; 524_600]),
                    _ => (404, b"not found".to_vec()),
                };
                write!(
                    stream,
                    "HTTP/1.1 {status} fixture\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len() + usize::from(path == "/cut") * 100
                )
                .unwrap();
                let _ = stream.write_all(&body);
            }
        });
        Self {
            base,
            requests,
            stop,
            worker: Some(worker),
        }
    }
}

#[test]
fn http_proxy_connect_authentication_is_used_by_the_actual_download_stack() {
    for (name, userinfo, expected_credentials) in [
        ("http-proxy", "user:pass", "dXNlcjpwYXNz"),
        ("http-proxy-colon", "user:p%3Aa%3Ass", "dXNlcjpwOmE6c3M="),
    ] {
        let root = Root::new(name);
        let origin = Server::start();
        let proxy = Server::connect_proxy();
        let settings = GeoUpdateSettings {
            proxy: proxy
                .base
                .replacen("http://", &format!("http://{userinfo}@"), 1),
            ..GeoUpdateSettings::default()
        };
        let sources = GeoSources {
            ipv4: vec![format!("{}/v4", origin.base)],
            ipv6: vec![format!("{}/v6", origin.base)],
        };
        let mut manager =
            GeoUpdateManager::with_sources(root.0.clone(), settings, sources).unwrap();
        manager.tick(SystemTime::now());
        assert!(finish(&mut manager));
        for expected in ["/v4", "/v6"] {
            let connect = proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(connect.starts_with("CONNECT 127.0.0.1:"));
            assert!(connect.lines().filter_map(|line| line.split_once(':')).any(
                |(name, value)| {
                    name.eq_ignore_ascii_case("Proxy-Authorization")
                        && value
                            .trim()
                            .split_once(' ')
                            .is_some_and(|(scheme, credentials)| {
                                scheme.eq_ignore_ascii_case("basic")
                                    && credentials == expected_credentials
                            })
                }
            ));
            assert_eq!(
                proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap(),
                expected
            );
        }
        assert!(matches!(
            origin.requests.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }
}

#[test]
fn socks5_credentials_and_local_vs_proxy_dns_follow_the_saved_uri() {
    for (scheme, atyp, host) in [("socks5", 1, "127.0.0.1"), ("socks5h", 3, "localhost")] {
        let root = Root::new(scheme);
        let origin = Server::start();
        let proxy = Server::socks_proxy("user", "p@ss");
        let endpoint = proxy.base.strip_prefix("http://").unwrap();
        let settings = GeoUpdateSettings {
            proxy: format!("{scheme}://us%65r:p%40ss@{endpoint}"),
            ..GeoUpdateSettings::default()
        };
        let target = origin.base.replace("127.0.0.1", "localhost");
        let sources = GeoSources {
            ipv4: vec![format!("{target}/v4")],
            ipv6: vec![format!("{target}/v6")],
        };
        let mut manager =
            GeoUpdateManager::with_sources(root.0.clone(), settings, sources).unwrap();
        manager.tick(SystemTime::now());
        assert!(finish(&mut manager));
        for path in ["/v4", "/v6"] {
            let auth: serde_json::Value =
                serde_json::from_str(&proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap())
                    .unwrap();
            assert_eq!(auth["username"], "user");
            assert_eq!(auth["password"], "p@ss");
            let connect: serde_json::Value =
                serde_json::from_str(&proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap())
                    .unwrap();
            assert_eq!(connect["atyp"], atyp);
            assert_eq!(connect["host"], host);
            assert_eq!(
                proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap(),
                path
            );
        }
        assert!(matches!(
            origin.requests.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }
}

#[test]
fn socks_credentials_with_colons_keep_username_and_password_separate() {
    for (username, encoded) in [("user", "user"), ("us:er", "us%3Aer")] {
        let root = Root::new("socks-colon");
        let origin = Server::start();
        let proxy = Server::socks_proxy(username, "p:a:ss");
        let endpoint = proxy.base.strip_prefix("http://").unwrap();
        let settings = GeoUpdateSettings {
            proxy: format!("socks5://{encoded}:p%3Aa%3Ass@{endpoint}"),
            ..GeoUpdateSettings::default()
        };
        let sources = GeoSources {
            ipv4: vec![format!("{}/v4", origin.base)],
            ipv6: vec![format!("{}/v6", origin.base)],
        };
        settings.save(&root.0).unwrap();
        assert_eq!(GeoUpdateSettings::load(&root.0).unwrap(), settings);
        let mut manager =
            GeoUpdateManager::with_sources(root.0.clone(), settings, sources).unwrap();
        manager.tick(SystemTime::now());
        assert!(finish(&mut manager));
        for path in ["/v4", "/v6"] {
            let auth: serde_json::Value =
                serde_json::from_str(&proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap())
                    .unwrap();
            assert_eq!(auth["username"], username);
            assert_eq!(auth["password"], "p:a:ss");
            let _ = proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(
                proxy.requests.recv_timeout(Duration::from_secs(3)).unwrap(),
                path
            );
        }
        assert!(matches!(
            origin.requests.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }
}

#[test]
fn socks_authentication_failure_is_explicit_without_direct_fallback_or_credential_disclosure() {
    let root = Root::new("socks-denied");
    let origin = Server::start();
    let proxy = Server::socks_proxy("user", "expected");
    let endpoint = proxy.base.strip_prefix("http://").unwrap();
    let settings = GeoUpdateSettings {
        proxy: format!("socks5://user:wrong-secret@{endpoint}"),
        ..GeoUpdateSettings::default()
    };
    let mut manager = GeoUpdateManager::with_sources(
        root.0.clone(),
        settings,
        GeoSources {
            ipv4: vec![format!("{}/v4", origin.base)],
            ipv6: vec![format!("{}/v6", origin.base)],
        },
    )
    .unwrap();
    manager.tick(SystemTime::now());
    assert!(!finish(&mut manager));
    for family in [&manager.status().ipv4, &manager.status().ipv6] {
        assert_eq!(family.phase, UpdatePhase::Failed);
        let error = family.update_error.as_ref().unwrap().to_string();
        assert!(error.contains("SOCKS authentication rejected"));
        assert!(!error.contains("wrong-secret"));
    }
    assert!(matches!(
        origin.requests.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn finish(manager: &mut GeoUpdateManager) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut installed = false;
    while manager.status().running && Instant::now() < deadline {
        installed |= manager.poll();
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !manager.status().running,
        "controlled update did not finish"
    );
    installed
}

#[test]
fn database_revision_ignores_progress_and_tracks_external_replacements_and_removal() {
    let root = Root::new("database-revision");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    std::fs::write(&paths.ipv4, xdb(false, "Initial")).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Initial")).unwrap();
    let mut manager = GeoUpdateManager::with_sources(
        root.0.clone(),
        GeoUpdateSettings::default(),
        GeoSources {
            ipv4: vec![],
            ipv6: vec![],
        },
    )
    .unwrap();
    let now = SystemTime::now();
    manager.tick(now);
    assert!(!finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Current);
    let original = manager.database_revision();
    assert!(
        original > 0,
        "initial observation publishes a database generation"
    );

    assert!(manager.request_update(now));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Checking);
    assert!(!finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Failed);
    assert_eq!(manager.database_revision(), original);

    let mut settings = manager.settings().clone();
    settings.update_days = 8;
    manager.save_settings(settings).unwrap();
    manager.tick(now);
    assert!(!finish(&mut manager));
    assert_eq!(manager.database_revision(), original);

    // A different length makes the replacement observable without filesystem timestamp sleeps.
    std::fs::write(&paths.ipv4, xdb(false, "External replacement")).unwrap();
    manager.tick(now + Duration::from_secs(61));
    assert!(!finish(&mut manager));
    let replaced = manager.database_revision();
    assert_eq!(replaced, original + 1);
    manager.tick(now + Duration::from_secs(122));
    assert!(!finish(&mut manager));
    assert_eq!(manager.database_revision(), replaced);

    std::fs::remove_file(&paths.ipv6).unwrap();
    manager.tick(now + Duration::from_secs(183));
    assert!(!finish(&mut manager));
    assert_eq!(manager.database_revision(), replaced + 1);
    assert!(!manager.status().ipv6.available);
}

#[test]
fn initial_observation_invalidates_a_cache_loaded_before_the_first_database_scan() {
    let root = Root::new("initial-database-generation");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    std::fs::write(&paths.ipv4, xdb(false, "Previous")).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Previous")).unwrap();
    let mut manager = GeoUpdateManager::with_sources(
        root.0.clone(),
        GeoUpdateSettings::default(),
        GeoSources {
            ipv4: vec![],
            ipv6: vec![],
        },
    )
    .unwrap();
    let mut cache = GeoCache::start(paths.clone(), true).unwrap();
    let address = "1.0.0.1".parse().unwrap();
    let wait = |cache: &mut GeoCache| {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            cache.refresh(&[address]);
            let result = cache.result(address);
            if result != GeoResult::Pending {
                return result;
            }
            assert!(
                Instant::now() < deadline,
                "local database query did not finish"
            );
            thread::sleep(Duration::from_millis(5));
        }
    };
    assert!(matches!(wait(&mut cache), GeoResult::Found(region) if region.country == "Previous"));
    let loaded_revision = manager.database_revision();
    std::fs::write(&paths.ipv4, xdb(false, "Replaced before scan")).unwrap();
    manager.tick(SystemTime::now());
    assert!(
        !finish(&mut manager),
        "the first observation does not claim an install"
    );
    assert_ne!(manager.database_revision(), loaded_revision);
    cache.reload(paths);
    assert!(
        matches!(wait(&mut cache), GeoResult::Found(region) if region.country == "Replaced before scan")
    );
}

#[test]
fn first_download_uses_ordered_fallback_and_installs_only_readable_family_databases() {
    if std::env::var_os("TM_GEODB_DIRECT_CHILD").is_none() {
        let environment_proxy = Server::start();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "first_download_uses_ordered_fallback_and_installs_only_readable_family_databases",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_GEODB_DIRECT_CHILD", "1")
            .env_remove("NO_PROXY")
            .env_remove("no_proxy");
        for name in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            child.env(name, &environment_proxy.base);
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            matches!(
                environment_proxy.requests.try_recv(),
                Err(mpsc::TryRecvError::Empty)
            ),
            "blank proxy must not inherit the process environment"
        );
        return;
    }
    let root = Root::new("first");
    let server = Server::start();
    let sources = GeoSources {
        ipv4: vec![
            format!("{}/missing", server.base),
            format!("{}/v4", server.base),
        ],
        ipv6: vec![format!("{}/v6", server.base)],
    };
    let mut manager =
        GeoUpdateManager::with_sources(root.0.clone(), GeoUpdateSettings::default(), sources)
            .unwrap();
    manager.tick(SystemTime::now());
    assert!(finish(&mut manager));
    assert_eq!(manager.database_revision(), 4);
    assert_eq!(
        (0..3)
            .map(|_| server
                .requests
                .recv_timeout(Duration::from_secs(3))
                .unwrap())
            .collect::<Vec<_>>(),
        vec!["/missing", "/v4", "/v6"]
    );
    assert!(manager.status().ipv4.available && manager.status().ipv6.available);
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Updated);
    assert_eq!(manager.status().ipv4.attempts.len(), 2);
    let database = GeoDatabase::load(&GeoPaths::in_root(&root.0));
    assert!(
        matches!(database.lookup("1.0.0.1".parse().unwrap()), GeoResult::Found(region) if region.country == "First")
    );
    assert!(
        matches!(database.lookup("2400::1".parse().unwrap()), GeoResult::Found(region) if region.country == "First")
    );
}

#[test]
fn committed_install_notification_survives_an_enabled_preserving_settings_generation() {
    let root = Root::new("committed-notice");
    let server = Server::start();
    let mut manager = GeoUpdateManager::with_sources(
        root.0.clone(),
        GeoUpdateSettings::default(),
        GeoSources {
            ipv4: vec![format!("{}/v4", server.base)],
            ipv6: vec![format!("{}/v6", server.base)],
        },
    )
    .unwrap();
    assert!(manager.request_update(SystemTime::now()));
    let paths = GeoPaths::in_root(&root.0);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let database = GeoDatabase::load(&paths);
        if matches!(database.lookup("2400::1".parse().unwrap()), GeoResult::Found(region) if region.country == "First")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "controlled install did not commit"
        );
        thread::sleep(Duration::from_millis(5));
    }
    // Do not poll before the save: completed disk replacement is not cancellable progress.
    let mut settings = manager.settings().clone();
    settings.update_days = 8;
    manager.save_settings(settings).unwrap();
    assert!(
        manager.poll(),
        "a committed replacement must still invalidate lookup caches"
    );
    assert_eq!(manager.database_revision(), 4);
    assert!(
        !manager.poll(),
        "the committed replacement is consumed once"
    );
}

#[test]
fn successful_install_keeps_old_queries_until_reload_then_invalidates_found_and_no_match() {
    let root = Root::new("cache-install");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    let mut previous = xdb(false, "Previous");
    let index = usize::try_from(u32::from_le_bytes(previous[8..12].try_into().unwrap())).unwrap();
    previous[index + 4..index + 8].copy_from_slice(&0x0100_0001_u32.to_le_bytes());
    std::fs::write(&paths.ipv4, previous).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Previous")).unwrap();
    let found = "1.0.0.1".parse().unwrap();
    let no_match = "1.0.0.2".parse().unwrap();
    let mut cache = GeoCache::start(paths.clone(), true).unwrap();
    let wait = |cache: &mut GeoCache| {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            cache.refresh(&[found, no_match]);
            if !matches!(cache.result(found), GeoResult::Pending)
                && !matches!(cache.result(no_match), GeoResult::Pending)
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "lookup generation did not finish"
            );
            thread::sleep(Duration::from_millis(5));
        }
    };
    wait(&mut cache);
    assert!(
        matches!(cache.result(found), GeoResult::Found(region) if region.country == "Previous")
    );
    assert_eq!(cache.result(no_match), GeoResult::NoMatch);
    let server = Server::start();
    let mut manager = GeoUpdateManager::with_sources(
        root.0.clone(),
        GeoUpdateSettings::default(),
        GeoSources {
            ipv4: vec![format!("{}/v4", server.base)],
            ipv6: vec![format!("{}/v6", server.base)],
        },
    )
    .unwrap();
    assert!(manager.request_update(SystemTime::now()));
    assert!(finish(&mut manager));
    wait(&mut cache);
    assert!(
        matches!(cache.result(found), GeoResult::Found(region) if region.country == "Previous")
    );
    assert_eq!(cache.result(no_match), GeoResult::NoMatch);
    cache.reload(paths);
    wait(&mut cache);
    for address in [found, no_match] {
        assert!(
            matches!(cache.result(address), GeoResult::Found(region) if region.country == "First")
        );
    }
}

#[test]
fn invalid_and_interrupted_updates_leave_existing_readable_databases_and_unrelated_files_intact() {
    let root = Root::new("invalid-cut");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    let old4 = xdb(false, "Previous");
    let old6 = xdb(true, "Previous");
    std::fs::write(&paths.ipv4, &old4).unwrap();
    std::fs::write(&paths.ipv6, &old6).unwrap();
    let unrelated = paths.ipv4.with_file_name("unrelated.tmp");
    std::fs::write(&unrelated, b"keep").unwrap();
    let server = Server::start();
    let sources = GeoSources {
        ipv4: vec![
            format!("{}/invalid", server.base),
            format!("{}/cut", server.base),
        ],
        ipv6: vec![format!("{}/missing", server.base)],
    };
    let mut manager =
        GeoUpdateManager::with_sources(root.0.clone(), GeoUpdateSettings::default(), sources)
            .unwrap();
    assert!(manager.request_update(SystemTime::now()));
    assert!(!finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Failed);
    assert!(manager.status().ipv4.available && manager.status().ipv6.available);
    assert!(
        manager.status().ipv4.attempts[0]
            .error
            .as_ref()
            .unwrap()
            .to_string()
            .contains("validate database")
    );
    assert!(
        manager.status().ipv4.attempts[1]
            .error
            .as_ref()
            .unwrap()
            .to_string()
            .contains("read response")
    );
    assert_eq!(std::fs::read(&paths.ipv4).unwrap(), old4);
    assert_eq!(std::fs::read(&paths.ipv6).unwrap(), old6);
    assert_eq!(std::fs::read(unrelated).unwrap(), b"keep");
    assert!(
        !std::fs::read_dir(paths.ipv4.parent().unwrap())
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .path()
                .extension()
                .is_some_and(|extension| extension == "part"))
    );
}

#[test]
fn seven_day_boundary_is_not_due_until_exceeded_and_manual_update_refreshes_both_families() {
    let root = Root::new("period");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    std::fs::write(&paths.ipv4, xdb(false, "Previous")).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Previous")).unwrap();
    let now = SystemTime::UNIX_EPOCH
        + Duration::from_secs(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        );
    for (path, modified) in [
        (&paths.ipv4, now - Duration::from_hours(168)),
        (&paths.ipv6, now),
    ] {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(modified))
            .unwrap();
    }
    let server = Server::start();
    let sources = GeoSources {
        ipv4: vec![format!("{}/v4", server.base)],
        ipv6: vec![format!("{}/v6", server.base)],
    };
    let mut manager =
        GeoUpdateManager::with_sources(root.0.clone(), GeoUpdateSettings::default(), sources)
            .unwrap();
    manager.tick(now);
    assert!(!finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Current);
    assert!(matches!(
        server.requests.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    manager.tick(now + Duration::from_secs(61));
    assert!(finish(&mut manager));
    assert_eq!(
        server
            .requests
            .recv_timeout(Duration::from_secs(3))
            .unwrap(),
        "/v4"
    );
    assert_eq!(manager.status().ipv6.phase, UpdatePhase::Current);
    assert!(manager.request_update(now + Duration::from_secs(62)));
    assert!(finish(&mut manager));
    assert_eq!(
        (0..2)
            .map(|_| server
                .requests
                .recv_timeout(Duration::from_secs(3))
                .unwrap())
            .collect::<Vec<_>>(),
        vec!["/v4", "/v6"]
    );
}

#[test]
fn disabling_an_inflight_download_prevents_fallback_install_and_late_activation_without_waiting() {
    let root = Root::new("disable");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    let old = xdb(false, "Previous");
    std::fs::write(&paths.ipv4, &old).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Previous")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let slow = format!("http://{}/slow", listener.local_addr().unwrap());
    let (started, starts) = mpsc::channel();
    let (release, releases) = mpsc::channel();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = headers(&mut stream);
        let body = xdb(false, "Replacement");
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        let middle = body.len() / 2;
        stream.write_all(&body[..middle]).unwrap();
        started.send(()).unwrap();
        releases.recv_timeout(Duration::from_secs(5)).unwrap();
        let _ = stream.write_all(&body[middle..]);
    });
    let fallback = Server::start();
    let sources = GeoSources {
        ipv4: vec![slow, format!("{}/v4", fallback.base)],
        ipv6: vec![format!("{}/v6", fallback.base)],
    };
    let mut manager =
        GeoUpdateManager::with_sources(root.0.clone(), GeoUpdateSettings::default(), sources)
            .unwrap();
    manager.request_update(SystemTime::now());
    starts.recv_timeout(Duration::from_secs(3)).unwrap();
    let mut settings = manager.settings().clone();
    settings.enabled = false;
    let now = Instant::now();
    manager.save_settings(settings).unwrap();
    assert!(now.elapsed() < Duration::from_secs(1));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Disabled);
    assert!(manager.is_cancelling());
    assert!(!manager.request_update(SystemTime::now()));
    manager.tick(SystemTime::now() + Duration::from_hours(24));
    release.send(()).unwrap();
    worker.join().unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while manager.is_cancelling() && Instant::now() < deadline {
        assert!(!manager.poll());
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!manager.is_cancelling());
    assert!(!manager.poll());
    assert_eq!(std::fs::read(&paths.ipv4).unwrap(), old);
    assert!(matches!(
        fallback.requests.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert!(!GeoUpdateSettings::load(&root.0).unwrap().enabled);
}

#[test]
fn install_failure_keeps_the_old_family_and_reports_partial_success_with_native_error() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let root = Root::new("install-lock");
    let paths = GeoPaths::in_root(&root.0);
    std::fs::create_dir_all(paths.ipv4.parent().unwrap()).unwrap();
    let old4 = xdb(false, "Previous");
    std::fs::write(&paths.ipv4, &old4).unwrap();
    std::fs::write(&paths.ipv6, xdb(true, "Previous")).unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&paths.ipv4)
        .unwrap();
    let server = Server::start();
    let sources = GeoSources {
        ipv4: vec![format!("{}/v4", server.base)],
        ipv6: vec![format!("{}/v6", server.base)],
    };
    let mut manager =
        GeoUpdateManager::with_sources(root.0.clone(), GeoUpdateSettings::default(), sources)
            .unwrap();
    manager.request_update(SystemTime::now());
    assert!(finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Failed);
    assert!(manager.status().ipv4.available);
    let error = manager.status().ipv4.update_error.as_ref().unwrap();
    assert_eq!(error.operation, "install database");
    assert!(matches!(error.windows_error, Some(5 | 32)));
    assert_eq!(manager.status().ipv6.phase, UpdatePhase::Updated);
    assert_eq!(std::fs::read(&paths.ipv4).unwrap(), old4);
    let database = GeoDatabase::load(&paths);
    assert!(
        matches!(database.lookup("1.0.0.1".parse().unwrap()), GeoResult::Found(region) if region.country == "Previous")
    );
    assert!(
        matches!(database.lookup("2400::1".parse().unwrap()), GeoResult::Found(region) if region.country == "First")
    );
    drop(lock);
    assert!(manager.request_update(SystemTime::now()));
    assert!(finish(&mut manager));
    assert_eq!(manager.status().ipv4.phase, UpdatePhase::Updated);
}
