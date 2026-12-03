//! The database downloader's agent. Kept private to this one worker.
use std::{
    fmt,
    io::{self, Read, Write},
    net::SocketAddr,
    time::{Duration, Instant},
};
use ureq::unversioned::{
    resolver::DefaultResolver,
    transport::{
        ConnectionDetails, Connector, NativeTlsConnector, NextTimeout, TcpConnector,
        TransportAdapter,
    },
};

pub(super) fn agent(proxy: &str, connect: Duration, global: Duration) -> io::Result<ureq::Agent> {
    let proxy = super::proxy::configuration(proxy)?;
    let socks = proxy
        .proxy
        .as_ref()
        .is_some_and(|proxy| proxy.protocol() == ureq::ProxyProtocol::Socks5);
    let config = ureq::Agent::config_builder()
        .tls_config(crate::http_client::tls_config())
        .proxy(proxy.proxy)
        .ip_family(ureq::config::IpFamily::Ipv4Only)
        .timeout_connect(Some(connect))
        .timeout_global(Some(global))
        .max_redirects(10)
        .build();
    Ok(if socks {
        ureq::Agent::with_parts(
            config,
            BoundedSocks {
                credentials: proxy.socks_credentials,
            }
            .chain(NativeTlsConnector::default()),
            DefaultResolver::default(),
        )
    } else {
        config.into()
    })
}

// TCP setup and the complete SOCKS greeting/auth/connect exchange share one deadline.
// Every blocking operation on this worker receives the remaining budget.
struct BoundedSocks {
    credentials: Option<(String, String)>,
}
impl fmt::Debug for BoundedSocks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BoundedSocks")
    }
}
fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|value| !value.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "SOCKS handshake deadline exceeded"))
}
type SocksTcp = <TcpConnector as Connector>::Out;
struct Handshake {
    stream: TransportAdapter<SocksTcp>,
    deadline: Instant,
    timeout: NextTimeout,
}
impl Read for Handshake {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_timeout(NextTimeout {
            after: remaining(self.deadline)?.into(),
            ..self.timeout
        });
        self.stream.read(buffer)
    }
}
impl Write for Handshake {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.set_timeout(NextTimeout {
            after: remaining(self.deadline)?.into(),
            ..self.timeout
        });
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}
fn target(address: SocketAddr) -> Vec<u8> {
    let mut bytes = vec![5, 1, 0];
    match address {
        SocketAddr::V4(address) => {
            bytes.push(1);
            bytes.extend_from_slice(&address.ip().octets());
        }
        SocketAddr::V6(address) => {
            bytes.push(4);
            bytes.extend_from_slice(&address.ip().octets());
        }
    }
    bytes.extend_from_slice(&address.port().to_be_bytes());
    bytes
}
fn handshake(
    stream: SocksTcp,
    deadline: Instant,
    details: &ConnectionDetails,
    target: &[u8],
    credentials: Option<&(String, String)>,
) -> io::Result<SocksTcp> {
    let mut socket = Handshake {
        stream: TransportAdapter::new(stream, details.current_time.clone()),
        deadline,
        timeout: details.timeout,
    };
    socket.write_all(if credentials.is_some() {
        &[5, 2, 2, 0]
    } else {
        &[5, 1, 0]
    })?;
    let mut reply = [0; 2];
    socket.read_exact(&mut reply)?;
    if reply[0] != 5 {
        return Err(io::Error::other("invalid SOCKS greeting version"));
    }
    match reply[1] {
        0 => {}
        2 if credentials.is_some() => {
            let (user, pass) =
                credentials.ok_or_else(|| io::Error::other("SOCKS authentication unavailable"))?;
            let mut packet = vec![
                1,
                u8::try_from(user.len())
                    .map_err(|_| io::Error::other("SOCKS username too long"))?,
            ];
            packet.extend_from_slice(user.as_bytes());
            packet.push(
                u8::try_from(pass.len())
                    .map_err(|_| io::Error::other("SOCKS password too long"))?,
            );
            packet.extend_from_slice(pass.as_bytes());
            socket.write_all(&packet)?;
            socket.read_exact(&mut reply)?;
            if reply != [1, 0] {
                return Err(io::Error::other("SOCKS authentication rejected"));
            }
        }
        _ => return Err(io::Error::other("SOCKS authentication method rejected")),
    }
    socket.write_all(target)?;
    let mut response = [0; 4];
    socket.read_exact(&mut response)?;
    if response[..3] != [5, 0, 0] {
        return Err(io::Error::other(format!(
            "SOCKS connection rejected (status {})",
            response[1]
        )));
    }
    let length = match response[3] {
        1 => 4,
        4 => 16,
        3 => {
            let mut length = [0];
            socket.read_exact(&mut length)?;
            usize::from(length[0])
        }
        _ => return Err(io::Error::other("invalid SOCKS reply address type")),
    };
    let mut bound = vec![0; length + 2];
    socket.read_exact(&mut bound)?;
    Ok(socket.stream.into_inner())
}
impl Connector for BoundedSocks {
    type Out = SocksTcp;
    fn connect(
        &self,
        details: &ConnectionDetails,
        _: Option<()>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        let proxy = details
            .config
            .proxy()
            .ok_or_else(|| io::Error::other("SOCKS proxy missing"))?;
        let deadline = Instant::now() + (*details.timeout.after).min(Duration::from_secs(60));
        let proxy_addresses =
            details
                .resolver
                .resolve(proxy.uri(), details.config, details.timeout)?;
        let targets =
            if proxy.resolve_target() {
                details
                    .addrs
                    .iter()
                    .copied()
                    .map(target)
                    .collect::<Vec<_>>()
            } else {
                let host = details
                    .uri
                    .host()
                    .ok_or_else(|| io::Error::other("SOCKS target host missing"))?;
                let port = details.uri.port_u16().unwrap_or(
                    if details.uri.scheme_str() == Some("https") {
                        443
                    } else {
                        80
                    },
                );
                let mut packet = vec![
                    5,
                    1,
                    0,
                    3,
                    u8::try_from(host.len())
                        .map_err(|_| io::Error::other("SOCKS target name too long"))?,
                ];
                packet.extend_from_slice(host.as_bytes());
                packet.extend_from_slice(&port.to_be_bytes());
                vec![packet]
            };
        let mut last = io::Error::new(io::ErrorKind::ConnectionRefused, "SOCKS connection refused");
        for target in &targets {
            for address in &proxy_addresses {
                let mut addrs = details.resolver.empty();
                addrs.push(*address);
                let proxy_details = ConnectionDetails {
                    uri: proxy.uri(),
                    addrs,
                    config: details.config,
                    request_level: details.request_level,
                    resolver: details.resolver,
                    now: details.now,
                    timeout: NextTimeout {
                        after: remaining(deadline)
                            .map_err(|error| transport_error(error, details.timeout.reason))?
                            .into(),
                        ..details.timeout
                    },
                    current_time: details.current_time.clone(),
                    run_connector: details.run_connector.clone(),
                    register_shutdown: details.register_shutdown.clone(),
                };
                match TcpConnector::default().connect(&proxy_details, None) {
                    Ok(Some(stream)) => {
                        return handshake(
                            stream,
                            deadline,
                            details,
                            target,
                            self.credentials.as_ref(),
                        )
                        .map(Some)
                        .map_err(|error| transport_error(error, details.timeout.reason));
                    }
                    Ok(None) => {
                        return Err(io::Error::other("SOCKS TCP connector unavailable").into());
                    }
                    Err(ureq::Error::Io(error))
                        if error.kind() == io::ErrorKind::ConnectionRefused =>
                    {
                        last = error;
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        Err(last.into())
    }
}
fn transport_error(error: io::Error, reason: ureq::Timeout) -> ureq::Error {
    if matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ) || error.get_ref().is_some_and(|inner| {
        matches!(
            inner.downcast_ref::<ureq::Error>(),
            Some(ureq::Error::Timeout(_))
        )
    }) {
        ureq::Error::Timeout(reason)
    } else {
        ureq::Error::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, net::TcpListener, thread, time::Instant};

    fn read_connect(stream: &mut impl Read) {
        let mut header = [0; 4];
        stream.read_exact(&mut header).unwrap();
        assert_eq!(&header[..3], &[5, 1, 0]);
        let length = match header[3] {
            1 => 4,
            4 => 16,
            3 => {
                let mut length = [0];
                stream.read_exact(&mut length).unwrap();
                usize::from(length[0])
            }
            _ => panic!("fixture address type"),
        };
        let mut target = vec![0; length + 2];
        stream.read_exact(&mut target).unwrap();
    }

    #[test]
    fn stalled_socks_greeting_returns_by_client_deadline_before_server_releases() {
        for phase in ["greeting", "authentication", "connect"] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let proxy = format!("socks5h://user:pass@{}", listener.local_addr().unwrap());
            let worker = thread::spawn(move || {
                let mut stream = crate::http_client::tests::accept(&listener);
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut greeting = [0; 2];
                stream.read_exact(&mut greeting).unwrap();
                let mut methods = vec![0; usize::from(greeting[1])];
                stream.read_exact(&mut methods).unwrap();
                if phase == "authentication" {
                    stream.write_all(&[5, 2]).unwrap();
                    let mut auth = [0; 2];
                    stream.read_exact(&mut auth).unwrap();
                    let mut username = vec![0; usize::from(auth[1])];
                    stream.read_exact(&mut username).unwrap();
                    let mut length = [0];
                    stream.read_exact(&mut length).unwrap();
                    let mut password = vec![0; usize::from(length[0])];
                    stream.read_exact(&mut password).unwrap();
                } else if phase == "connect" {
                    stream.write_all(&[5, 0]).unwrap();
                    read_connect(&mut stream);
                }
                thread::sleep(Duration::from_millis(700)); // own socket is always released
            });
            let agent = agent(
                &proxy,
                Duration::from_millis(150),
                Duration::from_millis(200),
            )
            .unwrap();
            let started = Instant::now();
            let result = agent.get("http://localhost:9/not-executed").call();
            let elapsed = started.elapsed();
            worker.join().unwrap();
            assert!(matches!(result, Err(ureq::Error::Timeout(_))));
            println!(
                "phase={phase} client_elapsed={elapsed:?} configured_connect=150ms server_release=700ms"
            );
            assert!(
                elapsed < Duration::from_millis(450),
                "client elapsed={elapsed:?}; server held greeting for 700ms"
            );
        }
    }

    #[test]
    fn https_over_socks_keeps_the_official_tls_connector() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = format!("socks5h://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let mut stream = crate::http_client::tests::accept(&listener);
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut greeting = [0; 2];
            stream.read_exact(&mut greeting).unwrap();
            let mut methods = vec![0; usize::from(greeting[1])];
            stream.read_exact(&mut methods).unwrap();
            stream.write_all(&[5, 0]).unwrap();
            read_connect(&mut stream);
            stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).unwrap();
            let mut record = [0; 5];
            stream.read_exact(&mut record).unwrap();
            record
        });
        let agent = agent(&proxy, Duration::from_millis(500), Duration::from_secs(1)).unwrap();
        assert!(
            agent
                .get("https://localhost:9/not-executed")
                .call()
                .is_err()
        );
        let record = worker.join().unwrap();
        assert_eq!(
            &record[..2],
            &[22, 3],
            "HTTPS must send a TLS ClientHello, not cleartext HTTP"
        );
    }
}
