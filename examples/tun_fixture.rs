//! Explicit one-shot TCP fixture. Never installs/starts a service or discovers routes/interfaces.
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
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
fn read_mappings(mut reader: impl Read) -> io::Result<Vec<FixtureTarget>> {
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
#[derive(Debug, Serialize, Deserialize)]
struct PeerReceipt {
    run_token: String,
    pid: u32,
    birth_filetime: u64,
    local: SocketAddr,
    remote: SocketAddr,
    upload_payload_bytes: usize,
    download_payload_bytes: usize,
    content_verified: bool,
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
fn peer(address: SocketAddr, token: &str, deadline: Instant) -> io::Result<serde_json::Value> {
    let listener = TcpListener::bind(address)?;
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
    let mut stream = TransferSocket {
        socket: stream,
        deadline,
    };
    let mut header = [0_u8; 48];
    stream.read_exact(&mut header)?;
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
        run_token: token.into(),
        pid: std::process::id(),
        birth_filetime: fixture_process_birth(std::process::id())?,
        local: stream.local_addr()?,
        remote: stream.peer_addr()?,
        upload_payload_bytes: UPLOAD,
        download_payload_bytes: DOWNLOAD,
        content_verified: true,
    };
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
    mappings: Vec<FixtureTarget>,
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
        let mut targets = vec![FixtureTarget {
            pid: std::process::id(),
            birth_filetime: fixture_process_birth(std::process::id())?,
            protocol: Protocol::Tcp,
            local,
            remote,
            mapping_receipt_sha256: None,
        }];
        targets.extend(mappings);
        let config = FixtureConfig {
            run_token: token.into(),
            selection,
            targets,
        };
        config.validate(
            std::process::id(),
            fixture_process_birth(std::process::id())?,
        )?;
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
        if peer.run_token != token
            || !peer.content_verified
            || peer.upload_payload_bytes != UPLOAD
            || peer.download_payload_bytes != DOWNLOAD
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer receipt mismatch",
            ));
        }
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
        return Err("peer <nonloopback-bind:port> <32hex-token> <new-output> | client <peer:port> <token> <automatic|all|luid:N> <service-pid> <new-output> [isolated-mapping-targets.json]".into());
    }
    let address: SocketAddr = args[2].parse()?;
    let token = &args[3];
    if !traffic_monitor_rs::process_monitor::fixture_provenance::fixture_endpoint_is_valid(address)
        || !token_valid(token)
    {
        return Err("explicit nonloopback unicast socket and 32hex token required".into());
    }
    let (output, selection, service_pid, mappings) = match args[1].as_str() {
        "peer" if args.len() == 5 => (&args[4], NetworkSelection::Automatic, 0, Vec::new()),
        "client" if args.len() == 7 || args.len() == 8 => {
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
            let mappings = if args.len() == 8 {
                read_mappings(std::fs::File::open(&args[7])?)?
            } else {
                Vec::new()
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
        peer(address, token, deadline)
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
