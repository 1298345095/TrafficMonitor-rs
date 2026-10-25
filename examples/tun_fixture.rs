//! Explicit one-shot TCP fixture. Never installs/starts a service or discovers routes/interfaces.
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    monitor::NetworkSelection,
    process_monitor::{
        Protocol,
        fixture_provenance::{FixtureConfig, FixtureReceipt, FixtureTarget, fixture_process_birth},
    },
    service::{PIPE_NAME, PipeClient},
};
const UPLOAD: usize = 4096;
const DOWNLOAD: usize = 2048;
const CHUNK: usize = 512;
const MAGIC: &[u8; 8] = b"TMTUN001";
fn token_valid(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn read_mapping_json<T: serde::de::DeserializeOwned>(mut reader: impl Read) -> io::Result<T> {
    let mut bytes = Vec::new();
    reader.by_ref().take(4097).read_to_end(&mut bytes)?;
    if bytes.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mapping receipt input exceeds 4KiB",
        ));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}
fn read_mappings(reader: impl Read) -> io::Result<Vec<FixtureTarget>> {
    read_mapping_json(reader)
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionReady {
    run_token: String,
    client_pid: u32,
    client_birth_filetime: u64,
    protocol: Protocol,
    local: SocketAddr,
    remote: SocketAddr,
    /// Mapping cutoff only; the original 45-second deadline is never renewed.
    deadline_unix_ms: u64,
}
impl ConnectionReady {
    fn client_target(&self) -> FixtureTarget {
        FixtureTarget {
            pid: self.client_pid,
            birth_filetime: self.client_birth_filetime,
            protocol: self.protocol,
            local: self.local,
            remote: self.remote,
            mapping_receipt_sha256: None,
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeferredMapping {
    connection_ready: ConnectionReady,
    /// Reference to independently reviewed provenance, not proof supplied by this parser.
    mapping_receipt_sha256: String,
    targets: Vec<FixtureTarget>,
}
fn read_deferred_mapping(
    reader: impl Read,
    ready: &ConnectionReady,
    selection: NetworkSelection,
    now_unix_ms: u64,
) -> io::Result<FixtureConfig> {
    let reply: DeferredMapping = read_mapping_json(reader)?;
    if reply.connection_ready != *ready
        || now_unix_ms >= ready.deadline_unix_ms
        || reply.targets.is_empty()
        || reply.targets.len() > 3
        || reply.mapping_receipt_sha256.len() != 64
        || !reply
            .mapping_receipt_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || reply.targets.iter().any(|target| {
            target.mapping_receipt_sha256.as_deref() != Some(reply.mapping_receipt_sha256.as_str())
                || target.protocol != Protocol::Tcp
                || target.local.is_ipv4() != ready.local.is_ipv4()
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "deferred mapping is stale, unbound or outside the exact fixture scope",
        ));
    }
    let mut targets = vec![ready.client_target()];
    targets.extend(reply.targets);
    let config = FixtureConfig {
        run_token: ready.run_token.clone(),
        selection,
        targets,
    };
    config.validate(ready.client_pid, ready.client_birth_filetime)?;
    if config.targets.iter().enumerate().any(|(index, target)| {
        config.targets[..index].iter().any(|prior| {
            target.pid == prior.pid
                && target.birth_filetime == prior.birth_filetime
                && target.protocol == prior.protocol
                && ((target.local == prior.local && target.remote == prior.remote)
                    || (target.local == prior.remote && target.remote == prior.local))
        })
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "duplicate mapped transport",
        ));
    }
    Ok(config)
}
enum MappingInput {
    Preloaded(Vec<FixtureTarget>),
    Deferred {
        ready_path: String,
        reply_path: String,
    },
}
fn unix_ms() -> io::Result<u64> {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_millis(),
    )
    .map_err(io::Error::other)
}
fn deferred_mapping(
    ready_path: &str,
    reply_path: &str,
    ready: &ConnectionReady,
    selection: NetworkSelection,
    cutoff: Instant,
) -> io::Result<FixtureConfig> {
    match std::fs::symlink_metadata(reply_path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
        Ok(_) => {
            return Err(io::Error::other(
                "deferred reply must not preexist connection-ready",
            ));
        }
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ready_path)?;
    file.write_all(&serde_json::to_vec_pretty(ready)?)?;
    file.sync_all()?;
    loop {
        if Instant::now() >= cutoff {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "no proven deferred mapping before fixed cutoff; no prelude or fallback",
            ));
        }
        match std::fs::File::open(reply_path) {
            Ok(file) => {
                if !file.metadata()?.is_file() {
                    return Err(io::Error::other("deferred reply must be a regular file"));
                }
                // Consume only the first published reply. Invalid/partial replies never retry.
                let config = read_deferred_mapping(file, ready, selection, unix_ms()?)?;
                if Instant::now() >= cutoff {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "mapping cutoff"));
                }
                return Ok(config);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error),
        }
    }
}
fn write_payload(
    writer: &mut impl Write,
    token: &str,
    direction: u8,
    length: usize,
    deadline: Instant,
) -> io::Result<()> {
    for index in 0..length / CHUNK {
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "fixture deadline"));
        }
        writer.write_all(&[direction])?;
        writer.write_all(
            &u32::try_from(index)
                .map_err(io::Error::other)?
                .to_le_bytes(),
        )?;
        writer.write_all(
            &u16::try_from(CHUNK)
                .map_err(io::Error::other)?
                .to_le_bytes(),
        )?;
        writer.write_all(&payload(token, direction, index))?;
    }
    Ok(())
}
fn read_payload(
    reader: &mut impl Read,
    token: &str,
    direction: u8,
    length: usize,
    deadline: Instant,
) -> io::Result<()> {
    for index in 0..length / CHUNK {
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "fixture deadline"));
        }
        let mut header = [0_u8; 7];
        reader.read_exact(&mut header)?;
        if header[0] != direction
            || header[1..5] != u32::try_from(index).unwrap_or(u32::MAX).to_le_bytes()
            || header[5..] != u16::try_from(CHUNK).unwrap_or(0).to_le_bytes()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "fixture chunk lineage mismatch",
            ));
        }
        let mut bytes = [0; CHUNK];
        reader.read_exact(&mut bytes)?;
        if bytes != payload(token, direction, index) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "fixture content mismatch",
            ));
        }
    }
    Ok(())
}
fn payload(token: &str, direction: u8, index: usize) -> [u8; CHUNK] {
    std::array::from_fn(|offset| {
        token.as_bytes()[(index + offset) % 32]
            ^ direction
            ^ u8::try_from(offset % 251).unwrap_or(0)
    })
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PeerPlatform {
    #[default]
    Windows,
    Linux,
}
#[derive(Debug, Serialize, Deserialize)]
struct PeerReceipt {
    #[serde(default)]
    platform: PeerPlatform,
    run_token: String,
    pid: u32,
    #[serde(default)]
    birth_filetime: Option<u64>,
    local: SocketAddr,
    remote: SocketAddr,
    upload_payload_bytes: usize,
    download_payload_bytes: usize,
    content_verified: bool,
}
impl PeerReceipt {
    fn validate(&self, token: &str) -> io::Result<()> {
        let identity_valid = self.pid != 0
            && match self.platform {
                PeerPlatform::Windows => self.birth_filetime.is_some_and(|birth| birth != 0),
                PeerPlatform::Linux => self.birth_filetime.is_none(),
            };
        if !identity_valid
            || self.run_token != token
            || !self.content_verified
            || self.upload_payload_bytes != UPLOAD
            || self.download_payload_bytes != DOWNLOAD
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer receipt mismatch",
            ));
        }
        Ok(())
    }
}
struct TransferSocket {
    socket: TcpStream,
    deadline: Instant,
}
impl TransferSocket {
    fn remaining(&self) -> io::Result<Duration> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "fixture deadline"));
        }
        Ok(remaining.min(Duration::from_secs(3)))
    }
    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }
    fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.socket.peer_addr()
    }
}
impl Read for TransferSocket {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(bytes)
    }
}
impl Write for TransferSocket {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(Some(self.remaining()?))?;
        self.socket.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
fn peer(
    listener: &TcpListener,
    token: &str,
    deadline: Instant,
    wait_for_mapping: bool,
) -> io::Result<serde_json::Value> {
    listener.set_nonblocking(true)?;
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "peer accept deadline",
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error),
        }
    };
    // Windows accepted sockets inherit the listener's nonblocking mode; timeout-based
    // protocol I/O must block until data or its explicitly bounded read/write timeout.
    stream.set_nonblocking(false)?;
    let mut stream = TransferSocket {
        socket: stream,
        deadline,
    };
    let mut header = [0_u8; 48];
    if wait_for_mapping {
        // Only the first byte may wait for deferred mapping/Arm. No deadline renewal;
        // all remaining handshake/transfer reads keep the ordinary 3-second cap.
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "fixture deadline"))?;
        stream.socket.set_read_timeout(Some(remaining))?;
        stream.socket.read_exact(&mut header[..1])?;
        stream.read_exact(&mut header[1..])?;
    } else {
        stream.read_exact(&mut header)?;
    }
    if &header[..8] != MAGIC
        || &header[8..40] != token.as_bytes()
        || header[40..44] != u32::try_from(UPLOAD).unwrap_or(0).to_le_bytes()
        || header[44..] != u32::try_from(DOWNLOAD).unwrap_or(0).to_le_bytes()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "fixture handshake mismatch",
        ));
    }
    read_payload(&mut stream, token, b'U', UPLOAD, deadline)?;
    write_payload(&mut stream, token, b'D', DOWNLOAD, deadline)?;
    let receipt = PeerReceipt {
        platform: PeerPlatform::Windows,
        run_token: token.into(),
        pid: std::process::id(),
        birth_filetime: Some(fixture_process_birth(std::process::id())?),
        local: stream.local_addr()?,
        remote: stream.peer_addr()?,
        upload_payload_bytes: UPLOAD,
        download_payload_bytes: DOWNLOAD,
        content_verified: true,
    };
    receipt.validate(token)?;
    let bytes = serde_json::to_vec(&receipt)?;
    stream.write_all(
        &u32::try_from(bytes.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    )?;
    stream.write_all(&bytes)?;
    Ok(
        serde_json::json!({"transport_passed":true,"capture_verified":false,"tun_verified":false,"role":"peer","receipt":receipt,"receipt_wire_bytes":bytes.len()+4}),
    )
}
fn lease(pipe: &mut PipeClient, requested: bool) -> io::Result<u32> {
    pipe.request_collection(requested)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = pipe.receive()? {
            return Ok(status.requests);
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "fixture lease response",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn fixture_reply(pipe: &mut PipeClient) -> io::Result<FixtureReceipt> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(reply) = pipe.receive_fixture()? {
            return reply
                .map_err(io::Error::other)?
                .ok_or_else(|| io::Error::other("missing fixture receipt"));
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "fixture evidence response",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn selected_etw_boundary(
    pipe: &mut PipeClient,
    deadline: Instant,
    last: &mut Option<traffic_monitor_rs::process_monitor::fixture_provenance::FixtureBoundary>,
) -> io::Result<traffic_monitor_rs::process_monitor::fixture_provenance::FixtureBoundary> {
    loop {
        if Instant::now() + Duration::from_secs(9) >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "selected ETW fixture boundary unavailable before deadline",
            ));
        }
        pipe.request_fixture_boundary()?;
        let reply_deadline = (Instant::now() + Duration::from_secs(3)).min(deadline);
        let boundary = loop {
            if let Some(boundary) = pipe.receive_fixture_boundary()? {
                break boundary;
            }
            if Instant::now() >= reply_deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "fixture boundary response",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        *last = Some(boundary.clone());
        if boundary.ready() {
            return Ok(boundary);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "one bounded fixture keeps the live socket, evidence window, response and unconditional lease release in one scope"
)]
fn client(
    address: SocketAddr,
    token: &str,
    selection: NetworkSelection,
    service_pid: u32,
    mappings: MappingInput,
    deadline: Instant,
) -> io::Result<serde_json::Value> {
    let mut pipe = PipeClient::connect(PIPE_NAME, service_pid)?;
    let requests = lease(&mut pipe, true)?;
    let mut last_boundary = None;
    let mut phase = "select_network";
    let mut workload_started = false;
    let outcome = (|| {
        pipe.select_network(selection)?;
        let response_deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if pipe.receive()?.is_some() {
                break;
            }
            if Instant::now() >= response_deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "fixture selection response",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // Observe the actual selected lease boundary before one Arm and one workload.
        phase = "selected_etw_boundary";
        let selected_boundary = selected_etw_boundary(&mut pipe, deadline, &mut last_boundary)?;
        phase = "connect_peer";
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
        let mut stream = TransferSocket {
            socket: stream,
            deadline,
        };
        let local = stream.local_addr()?;
        let remote = stream.peer_addr()?;
        let client_target = FixtureTarget {
            pid: std::process::id(),
            birth_filetime: fixture_process_birth(std::process::id())?,
            protocol: Protocol::Tcp,
            local,
            remote,
            mapping_receipt_sha256: None,
        };
        phase = "connection_ready_mapping";
        let config = match mappings {
            MappingInput::Preloaded(mappings) => {
                let mut targets = vec![client_target];
                targets.extend(mappings);
                FixtureConfig {
                    run_token: token.into(),
                    selection,
                    targets,
                }
            }
            MappingInput::Deferred {
                ready_path,
                reply_path,
            } => {
                // Retain the original tail/Arm allowance inside the original 45-second window.
                let cutoff = deadline
                    .checked_sub(Duration::from_secs(9))
                    .ok_or_else(|| io::Error::other("mapping deadline underflow"))?;
                let remaining = cutoff
                    .checked_duration_since(Instant::now())
                    .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "mapping cutoff"))?;
                let ready = ConnectionReady {
                    run_token: token.into(),
                    client_pid: client_target.pid,
                    client_birth_filetime: client_target.birth_filetime,
                    protocol: client_target.protocol,
                    local,
                    remote,
                    deadline_unix_ms: unix_ms()?
                        .checked_add(
                            u64::try_from(remaining.as_millis()).map_err(io::Error::other)?,
                        )
                        .ok_or_else(|| io::Error::other("mapping deadline overflow"))?,
                };
                deferred_mapping(&ready_path, &reply_path, &ready, selection, cutoff)?
            }
        };
        config.validate(
            std::process::id(),
            fixture_process_birth(std::process::id())?,
        )?;
        if Instant::now() + Duration::from_secs(9) >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "insufficient fixed evidence window",
            ));
        }
        phase = "arm_fixture";
        pipe.arm_fixture(config)?;
        fixture_reply(&mut pipe)?;
        phase = "transfer";
        workload_started = true;
        stream.write_all(MAGIC)?;
        stream.write_all(token.as_bytes())?;
        stream.write_all(&u32::try_from(UPLOAD).unwrap_or(0).to_le_bytes())?;
        stream.write_all(&u32::try_from(DOWNLOAD).unwrap_or(0).to_le_bytes())?;
        write_payload(&mut stream, token, b'U', UPLOAD, deadline)?;
        read_payload(&mut stream, token, b'D', DOWNLOAD, deadline)?;
        let mut size = [0; 4];
        stream.read_exact(&mut size)?;
        let size = usize::try_from(u32::from_le_bytes(size)).map_err(io::Error::other)?;
        if size > 2048 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer receipt exceeds cap",
            ));
        }
        let mut bytes = vec![0; size];
        stream.read_exact(&mut bytes)?;
        let peer: PeerReceipt = serde_json::from_slice(&bytes)?;
        peer.validate(token)?;
        if Instant::now() + Duration::from_secs(6) > deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "insufficient fixed evidence tail",
            ));
        }
        std::thread::sleep(Duration::from_secs(6));
        phase = "source_receipt";
        pipe.stop_fixture()?;
        let source = fixture_reply(&mut pipe)?;
        Ok(
            serde_json::json!({"role":"client","transport_passed":true,"source_complete":source.complete,"capture_verified":false,"tun_verified":false,
            "local":local,"remote":remote,"run_token":token,"requests_at_start":requests,"upload_payload_bytes":UPLOAD,"download_payload_bytes":DOWNLOAD,
            "upload_wire_bytes":48+UPLOAD+(UPLOAD/CHUNK)*7,"download_wire_bytes":DOWNLOAD+(DOWNLOAD/CHUNK)*7+size+4,"peer":peer,"source":source,"selected_boundary":selected_boundary}),
        )
    })();
    // Even failures close the window and release this exact connection; no retry or alternate workload.
    let failure_source = if outcome.is_err() && pipe.stop_fixture().is_ok() {
        fixture_reply(&mut pipe).ok()
    } else {
        None
    };
    let released = lease(&mut pipe, false);
    let mut report = match outcome {
        Ok(report) => report,
        Err(error) => {
            serde_json::json!({"role":"client","transport_passed":false,"capture_verified":false,"tun_verified":false,
        "run_token":token,"source":failure_source,"error_kind":format!("{:?}",error.kind()),"windows_error":error.raw_os_error(),"failed_operation":phase,"last_boundary":last_boundary,"workload_started":workload_started})
        }
    };
    match released {
        Ok(count) => report["requests_after_release"] = serde_json::json!(count),
        Err(error) => {
            report["release_error"] = serde_json::json!({"kind":format!("{:?}",error.kind()),"windows_error":error.raw_os_error()});
            report["transport_passed"] = serde_json::json!(false);
        }
    }
    Ok(report)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() < 5 {
        return Err("peer <nonloopback-bind:port> <32hex-token> <new-output> [--deferred-client] | client <peer:port> <token> <automatic|all|luid:N> <service-pid> <new-output> [isolated-mapping-targets.json | --deferred-mapping <new-ready.json> <new-reply.json>]. Pair deferred client with peer --deferred-client, which waits for the first byte only within its original 45s deadline. Deferred client connects without payload, publishes ready, then waits once for a proven mapping before Arm. Sniffing may prevent an outer socket: timeout/fail without prelude or fallback.".into());
    }
    let address: SocketAddr = args[2].parse()?;
    let token = &args[3];
    if !traffic_monitor_rs::process_monitor::fixture_provenance::fixture_endpoint_is_valid(address)
        || !token_valid(token)
    {
        return Err("explicit nonloopback unicast socket and 32hex token required".into());
    }
    let (output, selection, service_pid, mappings) = match args[1].as_str() {
        "peer" if args.len() == 5 || (args.len() == 6 && args[5] == "--deferred-client") => (
            &args[4],
            NetworkSelection::Automatic,
            0,
            MappingInput::Preloaded(Vec::new()),
        ),
        "client" if args.len() == 7 || args.len() == 8 || args.len() == 10 => {
            let selection = match args[4].as_str() {
                "automatic" => NetworkSelection::Automatic,
                "all" => NetworkSelection::All,
                value => NetworkSelection::Interface(
                    value
                        .strip_prefix("luid:")
                        .ok_or("invalid selection")?
                        .parse()?,
                ),
            };
            let mappings = match args.len() {
                8 => MappingInput::Preloaded(read_mappings(std::fs::File::open(&args[7])?)?),
                10 if args[7] == "--deferred-mapping" => MappingInput::Deferred {
                    ready_path: args[8].clone(),
                    reply_path: args[9].clone(),
                },
                7 => MappingInput::Preloaded(Vec::new()),
                _ => return Err("invalid deferred mapping invocation".into()),
            };
            (&args[6], selection, args[5].parse()?, mappings)
        }
        _ => return Err("invalid fixture invocation".into()),
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    let deadline = Instant::now() + Duration::from_secs(45);
    let outcome = if args[1] == "peer" {
        TcpListener::bind(address)
            .and_then(|listener| peer(&listener, token, deadline, args.len() == 6))
    } else {
        client(address, token, selection, service_pid, mappings, deadline)
    };
    let report = match &outcome {
        Ok(report) => report.clone(),
        Err(error) => {
            serde_json::json!({"transport_passed":false,"capture_verified":false,"tun_verified":false,"run_token":token,"error_kind":format!("{:?}",error.kind()),"windows_error":error.raw_os_error()})
        }
    };
    file.write_all(&serde_json::to_vec_pretty(&report)?)?;
    file.sync_all()?;
    let report = outcome?;
    if report["transport_passed"] != true
        || (args[1] == "client" && report["source_complete"] != true)
    {
        return Err(
            "fixture/source evidence incomplete; original bounded receipt preserved".into(),
        );
    }
    println!(
        "bounded fixture finished; capture/TUN acceptance requires independent provenance review"
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linux_peer_receipt_has_no_fabricated_windows_birth() {
        let value = serde_json::json!({
            "platform":"linux", "pid":73, "birth_filetime":null,
            "run_token":"0123456789abcdef0123456789abcdef",
            "local":"192.0.2.2:41010", "remote":"192.0.2.1:6000",
            "upload_payload_bytes":4096, "download_payload_bytes":2048,
            "content_verified":true
        });
        let receipt: PeerReceipt = serde_json::from_value(value).unwrap();
        receipt
            .validate("0123456789abcdef0123456789abcdef")
            .unwrap();
        let wire = serde_json::to_value(receipt).unwrap();
        assert_eq!(wire["platform"], "linux");
        assert!(wire["birth_filetime"].is_null());
    }
    #[test]
    fn fixed_protocol_matches_frozen_wire_vectors_and_worked_byte_samples() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/tun-protocol-vectors.json"))
                .unwrap();
        let decode = |key: &str| -> Vec<u8> {
            vectors[key]
                .as_str()
                .unwrap()
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect()
        };
        let token = vectors["token"].as_str().unwrap();
        let mut upload = Vec::from(MAGIC.as_slice());
        upload.extend_from_slice(token.as_bytes());
        upload.extend_from_slice(&4096_u32.to_le_bytes());
        upload.extend_from_slice(&2048_u32.to_le_bytes());
        assert_eq!(upload, decode("header_hex"));
        let deadline = Instant::now() + Duration::from_secs(1);
        write_payload(&mut upload, token, b'U', UPLOAD, deadline).unwrap();
        assert_eq!(upload.len(), 4200);
        assert_eq!(upload, decode("upload_wire_hex"));
        assert_eq!(&upload[48..55], decode("upload_chunk0_header_hex"));
        let mut download = Vec::new();
        write_payload(&mut download, token, b'D', DOWNLOAD, deadline).unwrap();
        assert_eq!(download, decode("download_chunks_hex"));
        assert_eq!(
            payload(token, b'U', 0)[..16],
            decode("upload_payload0_first16_hex")
        );
        assert_eq!(
            payload(token, b'U', 0)[248..258],
            decode("upload_payload0_offsets248_257_hex")
        );
        assert_eq!(
            payload(token, b'D', 0)[..16],
            decode("download_payload0_first16_hex")
        );
    }
    #[test]
    fn peer_identity_preserves_legacy_windows_and_rejects_platform_birth_contradictions() {
        #[derive(Deserialize)]
        struct OldWindowsIdentity {
            pid: u32,
            birth_filetime: u64,
        }
        const TOKEN: &str = "0123456789abcdef0123456789abcdef";
        let legacy = serde_json::json!({
            "pid":42, "birth_filetime":123, "run_token":TOKEN,
            "local":"192.0.2.2:41010", "remote":"192.0.2.1:6000",
            "upload_payload_bytes":4096, "download_payload_bytes":2048, "content_verified":true
        });
        let receipt: PeerReceipt = serde_json::from_value(legacy.clone()).unwrap();
        receipt.validate(TOKEN).unwrap();
        assert_eq!(receipt.platform, PeerPlatform::Windows);
        let new_windows = serde_json::to_value(&receipt).unwrap();
        let old: OldWindowsIdentity = serde_json::from_value(new_windows).unwrap();
        assert_eq!((old.pid, old.birth_filetime), (42, 123));
        let mut linux = legacy.clone();
        linux["platform"] = serde_json::json!("linux");
        linux.as_object_mut().unwrap().remove("birth_filetime");
        serde_json::from_value::<PeerReceipt>(linux.clone())
            .unwrap()
            .validate(TOKEN)
            .unwrap();
        for (platform, birth, pid) in [
            ("windows", serde_json::Value::Null, 42),
            ("windows", serde_json::json!(0), 42),
            ("windows", serde_json::json!(123), 0),
            ("linux", serde_json::json!(0), 73),
            ("linux", serde_json::json!(123), 73),
            ("linux", serde_json::Value::Null, 0),
        ] {
            let mut invalid = legacy.clone();
            invalid["platform"] = serde_json::json!(platform);
            invalid["birth_filetime"] = birth;
            invalid["pid"] = serde_json::json!(pid);
            assert!(
                serde_json::from_value::<PeerReceipt>(invalid)
                    .unwrap()
                    .validate(TOKEN)
                    .is_err()
            );
        }
        let mut unknown = legacy;
        unknown["platform"] = serde_json::json!("unknown");
        assert!(serde_json::from_value::<PeerReceipt>(unknown).is_err());
        linux.as_object_mut().unwrap().remove("platform");
        assert!(
            serde_json::from_value::<PeerReceipt>(linux)
                .unwrap()
                .validate(TOKEN)
                .is_err()
        );
    }
    #[test]
    fn deferred_peer_waits_for_mapping_but_retains_ordinary_and_deadline_timeouts() {
        const TOKEN: &str = "0123456789abcdef0123456789abcdef";
        let spawn = |deferred, budget| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let worker = std::thread::spawn(move || {
                let started = Instant::now();
                let outcome = peer(&listener, TOKEN, started + budget, deferred);
                (started.elapsed(), outcome)
            });
            let stream = TcpStream::connect(address).unwrap();
            (stream, worker)
        };
        let (_ordinary, ordinary) = spawn(false, Duration::from_secs(7));
        let (deferred_stream, deferred) = spawn(true, Duration::from_secs(7));
        let (_expired, expired) = spawn(true, Duration::from_millis(150));
        let (mut partial, partial_worker) = spawn(true, Duration::from_secs(7));
        partial.write_all(&MAGIC[..1]).unwrap();
        // Model a valid independently supplied mapping later than the ordinary 3s peer wait.
        std::thread::sleep(Duration::from_millis(3300));
        for (label, worker, minimum, maximum) in [
            (
                "ordinary",
                ordinary,
                Duration::from_secs(2),
                Duration::from_millis(4500),
            ),
            (
                "partial handshake",
                partial_worker,
                Duration::from_secs(2),
                Duration::from_millis(4500),
            ),
            (
                "original deadline",
                expired,
                Duration::from_millis(50),
                Duration::from_secs(1),
            ),
        ] {
            let (elapsed, outcome) = worker.join().unwrap();
            let error = outcome.unwrap_err();
            eprintln!(
                "self-owned loopback {label}: {elapsed:?}, {:?}",
                error.kind()
            );
            assert!(
                matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ),
                "{label}: {error}"
            );
            assert!(
                elapsed >= minimum,
                "{label} did not actually wait: {elapsed:?}"
            );
            assert!(
                elapsed < maximum,
                "{label} renewed or extended its timeout: {elapsed:?}"
            );
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut stream = TransferSocket {
            socket: deferred_stream,
            deadline,
        };
        let transfer = (|| -> io::Result<()> {
            stream.write_all(MAGIC)?;
            stream.write_all(TOKEN.as_bytes())?;
            stream.write_all(&u32::try_from(UPLOAD).unwrap().to_le_bytes())?;
            stream.write_all(&u32::try_from(DOWNLOAD).unwrap().to_le_bytes())?;
            write_payload(&mut stream, TOKEN, b'U', UPLOAD, deadline)?;
            read_payload(&mut stream, TOKEN, b'D', DOWNLOAD, deadline)?;
            let mut size = [0; 4];
            stream.read_exact(&mut size)?;
            let size = usize::try_from(u32::from_le_bytes(size)).unwrap();
            assert!(size <= 2048);
            let mut receipt = vec![0; size];
            stream.read_exact(&mut receipt)?;
            let receipt: PeerReceipt = serde_json::from_slice(&receipt)?;
            assert!(receipt.content_verified);
            assert_eq!(receipt.run_token, TOKEN);
            Ok(())
        })();
        let (elapsed, outcome) = deferred.join().unwrap();
        eprintln!("self-owned loopback deferred peer: {elapsed:?}, {outcome:?}");
        assert!(
            outcome.is_ok(),
            "deferred peer rejected a delayed mapped client: {outcome:?}"
        );
        assert!(elapsed >= Duration::from_secs(3));
        transfer.unwrap();
    }
    #[test]
    fn deferred_reply_is_bound_to_the_live_connection_and_receipt() {
        let ready = ConnectionReady {
            run_token: "0123456789abcdef0123456789abcdef".into(),
            client_pid: 42,
            client_birth_filetime: 123,
            protocol: Protocol::Tcp,
            local: "192.0.2.1:5000".parse().unwrap(),
            remote: "203.0.113.2:443".parse().unwrap(),
            deadline_unix_ms: 45000,
        };
        let reply = serde_json::json!({
            "connection_ready": ready,
            "mapping_receipt_sha256": "a".repeat(64),
            "targets": [{"pid": 73, "birth_filetime": 456, "protocol": "Tcp",
                "local": "192.0.2.1:6000", "remote": "203.0.113.2:443",
                "mapping_receipt_sha256": "a".repeat(64)}]
        });
        let parse = |value: &serde_json::Value, now| {
            read_deferred_mapping(
                serde_json::to_vec(value).unwrap().as_slice(),
                &ready,
                NetworkSelection::Automatic,
                now,
            )
        };
        let config = parse(&reply, 44000).unwrap();
        assert_eq!(config.targets.len(), 2);
        assert_eq!(config.targets[1].local.port(), 6000);
        for (field, wrong) in [
            (
                "run_token",
                serde_json::json!("fedcba9876543210fedcba9876543210"),
            ),
            ("client_pid", serde_json::json!(43)),
            ("client_birth_filetime", serde_json::json!(124)),
            ("protocol", serde_json::json!("Udp")),
            ("local", serde_json::json!("192.0.2.1:4999")),
            ("remote", serde_json::json!("203.0.113.3:443")),
            ("deadline_unix_ms", serde_json::json!(44999)),
        ] {
            let mut stale = reply.clone();
            stale["connection_ready"][field] = wrong;
            assert!(parse(&stale, 44000).is_err(), "unbound {field}");
        }
        let mut unreferenced = reply.clone();
        unreferenced["targets"][0]["mapping_receipt_sha256"] = serde_json::json!("b".repeat(64));
        assert!(parse(&unreferenced, 44000).is_err());
        assert!(parse(&reply, 45000).is_err(), "deadline cannot renew");
        let mut duplicate = reply.clone();
        duplicate["targets"][0] = serde_json::json!({"pid": 42, "birth_filetime": 123,
            "protocol": "Tcp", "local": "192.0.2.1:5000", "remote": "203.0.113.2:443",
            "mapping_receipt_sha256": "a".repeat(64)});
        assert!(
            parse(&duplicate, 44000).is_err(),
            "an inner echo is no extra mapped transport"
        );
        for targets in [
            serde_json::json!([]),
            serde_json::json!(vec![reply["targets"][0].clone(); 4]),
        ] {
            let mut unproven = reply.clone();
            unproven["targets"] = targets;
            assert!(
                parse(&unproven, 44000).is_err(),
                "one to three extra targets required"
            );
        }
        for (field, wrong) in [
            ("birth_filetime", serde_json::json!(0)),
            ("protocol", serde_json::json!("Udp")),
            ("local", serde_json::json!("127.0.0.1:6000")),
            ("mapping_receipt_sha256", serde_json::Value::Null),
        ] {
            let mut unproven = reply.clone();
            unproven["targets"][0][field] = wrong;
            assert!(parse(&unproven, 44000).is_err(), "unproven mapped {field}");
        }
    }
    #[test]
    fn mapping_input_stops_reading_at_the_advertised_limit_before_json_parsing() {
        struct Counted {
            cursor: io::Cursor<Vec<u8>>,
            consumed: usize,
        }
        impl Read for Counted {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                let count = self.cursor.read(buffer)?;
                self.consumed += count;
                Ok(count)
            }
        }
        let mut reader = Counted {
            cursor: io::Cursor::new(vec![b' '; 5000]),
            consumed: 0,
        };
        assert!(read_mappings(&mut reader).is_err());
        assert_eq!(
            reader.consumed, 4097,
            "4KiB acceptance limit must bound actual file reads, including one overflow probe byte"
        );
        reader.cursor.set_position(0);
        reader.consumed = 0;
        assert!(read_mapping_json::<DeferredMapping>(&mut reader).is_err());
        assert_eq!(
            reader.consumed, 4097,
            "deferred reply has the same read cap"
        );
        assert!(read_mappings(&b"[]"[..]).unwrap().is_empty());
    }
    #[test]
    fn bounded_transfer_uses_run_and_chunk_lineage_and_checks_exact_bytes() {
        let token = "0123456789abcdef0123456789abcdef";
        let mut wire = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(1);
        write_payload(&mut wire, token, b'U', UPLOAD, deadline).unwrap();
        assert_eq!(wire.len(), 4152);
        read_payload(&mut wire.as_slice(), token, b'U', UPLOAD, deadline).unwrap();
        assert!(
            read_payload(
                &mut wire.as_slice(),
                "fedcba9876543210fedcba9876543210",
                b'U',
                UPLOAD,
                deadline
            )
            .is_err()
        );
        wire[7] ^= 1;
        assert!(read_payload(&mut wire.as_slice(), token, b'U', UPLOAD, deadline).is_err());
    }
}
