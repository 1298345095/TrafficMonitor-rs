use super::*;
use native_tls::{Identity, TlsAcceptor};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use ureq::tls::Certificate;

const CERTIFICATE: &[u8] = include_bytes!("../../tests/fixtures/tls/localhost.cert.pem");
const PRIVATE_KEY: &[u8] = include_bytes!("../../tests/fixtures/tls/localhost.key.pem");
const GZIP_BODY: &[u8] = include_bytes!("../../tests/fixtures/tls/response.gz");
const IO_TIMEOUT: Duration = Duration::from_secs(3);
const ACCEPT_POLL: Duration = Duration::from_millis(5);
const MAX_REQUEST_BYTES: usize = 16 * 1024;

/// A failed client must not leave a fixture blocked forever in accept/join.
pub(crate) fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + IO_TIMEOUT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
                stream.set_write_timeout(Some(IO_TIMEOUT)).unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "fixture client never connected");
                thread::sleep(ACCEPT_POLL);
            }
            Err(error) => panic!("fixture accept failed: {error}"),
        }
    }
}

struct Server {
    port: u16,
    worker: Option<JoinHandle<bool>>,
}
impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let identity = Identity::from_pkcs8(CERTIFICATE, PRIVATE_KEY).unwrap();
        let acceptor = TlsAcceptor::new(identity).unwrap();
        let worker = thread::spawn(move || {
            let Ok(mut stream) = acceptor.accept(accept(&listener)) else {
                return false;
            };
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") && request.len() < MAX_REQUEST_BYTES {
                let mut byte = [0];
                if stream.read_exact(&mut byte).is_err() {
                    return false;
                }
                request.push(byte[0]);
            }
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: gzip\r\nConnection: close\r\n\r\n", GZIP_BODY.len()).unwrap();
            stream.write_all(GZIP_BODY).unwrap();
            true
        });
        Self {
            port,
            worker: Some(worker),
        }
    }
    fn url(&self, host: &str) -> String {
        format!("https://{host}:{}/fixture", self.port)
    }
    fn finish(mut self) -> bool {
        self.worker.take().unwrap().join().unwrap()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn fixture_agent(tls: TlsConfig, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .ip_family(ureq::config::IpFamily::Ipv4Only)
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn locally_trusted_tls() -> TlsConfig {
    // Only this agent trusts the fixture; the Windows certificate stores are untouched.
    TlsConfig::builder()
        .provider(tls_config().provider())
        .root_certs(RootCerts::new_with_certs(&[Certificate::from_pem(
            CERTIFICATE,
        )
        .unwrap()]))
        .build()
}

#[test]
fn native_https_with_an_agent_local_root_preserves_gzip_decoding() {
    let server = Server::new();
    let body = fixture_agent(locally_trusted_tls(), IO_TIMEOUT)
        .get(server.url("localhost"))
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
    assert_eq!(body, "native TLS fixture");
    assert!(server.finish());
}

#[test]
fn system_roots_reject_the_untrusted_fixture_certificate() {
    let server = Server::new();
    let result = fixture_agent(tls_config(), IO_TIMEOUT)
        .get(server.url("localhost"))
        .call();
    assert!(
        matches!(result, Err(ureq::Error::NativeTls(_))),
        "unexpected result: {result:?}"
    );
    assert!(!server.finish());
}

#[test]
fn a_trusted_certificate_still_requires_the_correct_hostname() {
    let server = Server::new();
    let result = fixture_agent(locally_trusted_tls(), IO_TIMEOUT)
        .get(server.url("127.0.0.1"))
        .call();
    assert!(
        matches!(result, Err(ureq::Error::NativeTls(_))),
        "unexpected result: {result:?}"
    );
    assert!(!server.finish());
}

#[test]
fn a_stalled_tls_handshake_keeps_the_global_deadline() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "https://localhost:{}/fixture",
        listener.local_addr().unwrap().port()
    );
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let server = thread::spawn(move || {
        let _stream = accept(&listener);
        let _ = hold.recv_timeout(IO_TIMEOUT);
    });
    let agent = fixture_agent(tls_config(), Duration::from_millis(300));
    let started = Instant::now();
    let result = agent.get(url).call();
    let elapsed = started.elapsed();
    let _ = release.send(());
    server.join().unwrap();
    assert!(
        matches!(result, Err(ureq::Error::Timeout(_))),
        "unexpected result: {result:?}"
    );
    assert!(
        elapsed < Duration::from_secs(2),
        "TLS handshake exceeded its deadline: {elapsed:?}"
    );
}

#[test]
#[ignore = "requires external HTTPS access and the machine's Windows trust store"]
fn system_roots_can_reach_public_https() {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls_config())
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let response = agent.get("https://www.microsoft.com/").call().unwrap();
    eprintln!(
        "Windows system-root HTTPS smoke: HTTP {}",
        response.status()
    );
}
