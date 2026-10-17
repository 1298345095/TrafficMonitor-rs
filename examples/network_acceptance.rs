//! Ordinary-permission acceptance client for an already-installed candidate service.
//! Never installs, elevates, starts/stops SCM, or uses the desktop/taskbar.
use std::{
    io::{self, BufRead, Read, Write},
    net::{TcpListener, TcpStream, UdpSocket},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_monitor::{CaptureState, ProcessSnapshot},
    service::{self, PIPE_NAME, PipeClient, ServiceState},
};

const UPLOAD: usize = 64 * 1024;
const DOWNLOAD: usize = 32 * 1024;
const CHUNK: usize = 1024;

struct Peer(Child);
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn receive(client: &mut PipeClient, diagnostics: bool) -> io::Result<ProcessSnapshot> {
    if diagnostics {
        client.request_snapshot_with_attribution_diagnostics()?;
    } else {
        client.request_snapshot()?;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(snapshot) = client.receive_snapshot()? {
            return Ok(snapshot);
        }
        if Instant::now() > deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "snapshot response timed out",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn lease(client: &mut PipeClient, enabled: bool) -> io::Result<u32> {
    client.request_collection(enabled)?;
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if let Some(status) = client.receive()? {
            return Ok(status.requests);
        }
        if Instant::now() > deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "collection lease response timed out",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn peer(ipv6: bool, udp: bool) -> io::Result<()> {
    if udp {
        let socket = UdpSocket::bind(if ipv6 { "[::1]:0" } else { "127.0.0.1:0" })?;
        socket.set_read_timeout(Some(Duration::from_secs(15)))?;
        println!("{}", socket.local_addr()?);
        io::stdout().flush()?;
        let mut remote = None;
        let mut buffer = [0; CHUNK + 1];
        for _ in 0..UPLOAD / CHUNK {
            let (count, address) = socket.recv_from(&mut buffer)?;
            if count != CHUNK || buffer[..count].iter().any(|b| *b != 0x5a) {
                return Err(io::Error::other("UDP upload content mismatch"));
            }
            if remote.is_some_and(|prior| prior != address) {
                return Err(io::Error::other("UDP peer changed"));
            }
            remote = Some(address);
        }
        let remote = remote.ok_or_else(|| io::Error::other("missing UDP remote"))?;
        for _ in 0..DOWNLOAD / CHUNK {
            socket.send_to(&[0xa5; CHUNK], remote)?;
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_secs(7));
        return Ok(());
    }
    let listener = TcpListener::bind(if ipv6 { "[::1]:0" } else { "127.0.0.1:0" })?;
    println!("{}", listener.local_addr()?);
    io::stdout().flush()?;
    let (mut stream, _) = listener.accept()?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    let mut buffer = vec![0; UPLOAD];
    stream.read_exact(&mut buffer)?;
    if buffer.iter().any(|byte| *byte != 0x5a) {
        return Err(io::Error::other("fixture upload content mismatch"));
    }
    for _ in 0..DOWNLOAD / CHUNK {
        stream.write_all(&vec![0xa5; CHUNK])?;
        std::thread::sleep(Duration::from_millis(40));
    }
    // Keep the process identity queryable until all ETW buffers have arrived.
    std::thread::sleep(Duration::from_secs(7));
    Ok(())
}
fn transfer(address: &str, ipv6: bool, udp: bool) -> io::Result<()> {
    if udp {
        let socket = UdpSocket::bind(if ipv6 { "[::1]:0" } else { "127.0.0.1:0" })?;
        socket.connect(address)?;
        socket.set_read_timeout(Some(Duration::from_secs(15)))?;
        for _ in 0..UPLOAD / CHUNK {
            socket.send(&[0x5a; CHUNK])?;
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut buffer = [0; CHUNK + 1];
        for _ in 0..DOWNLOAD / CHUNK {
            let count = socket.recv(&mut buffer)?;
            if count != CHUNK || buffer[..count].iter().any(|b| *b != 0xa5) {
                return Err(io::Error::other("UDP download content mismatch"));
            }
        }
        return Ok(());
    }
    let mut stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    for _ in 0..UPLOAD / CHUNK {
        stream.write_all(&[0x5a; CHUNK])?;
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut buffer = vec![0; DOWNLOAD];
    stream.read_exact(&mut buffer)?;
    if buffer.iter().any(|byte| *byte != 0xa5) {
        return Err(io::Error::other("TCP download content mismatch"));
    }
    Ok(())
}
fn spawn_peer(ipv6: bool, udp: bool) -> io::Result<(Peer, String)> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--peer")
        .creation_flags(0x0800_0000)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    if ipv6 {
        command.arg("--ipv6");
    }
    if udp {
        command.arg("--udp");
    }
    let mut child = Peer(command.spawn()?);
    let mut address = String::new();
    io::BufReader::new(
        child
            .0
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("fixture stdout missing"))?,
    )
    .read_line(&mut address)?;
    Ok((child, address.trim().to_owned()))
}
#[allow(
    clippy::too_many_lines,
    reason = "bounded acceptance scenario keeps child, lease and report lifetimes together"
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().collect();
    let ipv6 = arguments.iter().any(|argument| argument == "--ipv6");
    let udp = arguments.iter().any(|argument| argument == "--udp");
    let diagnostics = arguments
        .iter()
        .any(|argument| argument == "--attribution-diagnostics");
    if arguments.iter().any(|argument| argument == "--peer") {
        return Ok(peer(ipv6, udp)?);
    }
    let output = arguments
        .iter()
        .position(|argument| argument == "--output")
        .and_then(|index| arguments.get(index + 1))
        .ok_or("pass --output <report.json>; service must already be installed and running")?;
    if arguments
        .iter()
        .any(|argument| argument == "--fixture-only")
    {
        let (child, address) = spawn_peer(ipv6, udp)?;
        transfer(&address, ipv6, udp)?;
        std::fs::write(
            output,
            serde_json::to_vec_pretty(
                &serde_json::json!({"transport_passed":true,"capture_verified":false,"ipv6":ipv6,"protocol":if udp{"UDP"}else{"TCP"},"client_pid":std::process::id(),"peer_pid":child.0.id(),"application_payload_upload_download":[UPLOAD,DOWNLOAD]}),
            )?,
        )?;
        println!("transport fixture passed; ETW capture not exercised; report={output}");
        return Ok(());
    }
    let pid = match service::query()? {
        ServiceState::Running { pid } => pid,
        state => return Err(format!("candidate service is not running: {state:?}").into()),
    };
    let mut client = PipeClient::connect(PIPE_NAME, pid)?;
    let loopback = traffic_monitor_rs::process_monitor::NetworkTopology::query()?
        .interfaces
        .into_iter()
        .find(|i| i.connected && i.loopback)
        .ok_or("no connected loopback interface")?;
    client.select_network(traffic_monitor_rs::monitor::NetworkSelection::Interface(
        loopback.id,
    ))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while client.receive()?.is_none() {
        if Instant::now() > deadline {
            return Err("network selection response timed out".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    lease(&mut client, true)?;
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let snapshot = receive(&mut client, diagnostics)?;
        if snapshot.state == CaptureState::Available {
            break;
        }
        if matches!(
            snapshot.state,
            CaptureState::Failed | CaptureState::Interrupted
        ) {
            return Err(format!("capture unavailable: {snapshot:?}").into());
        }
        if Instant::now() > deadline {
            return Err(format!("capture did not become ready: {snapshot:?}").into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let (child, address) = spawn_peer(ipv6, udp)?;
    let peer_pid = child.0.id();
    let transfer = std::thread::spawn(move || transfer(&address, ipv6, udp));
    let own_pid = std::process::id();
    let mut samples = Vec::new();
    let mut previous = None;
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        let mut snapshot = receive(&mut client, diagnostics)?;
        if previous != Some((snapshot.session_id, snapshot.sequence)) {
            previous = Some((snapshot.session_id, snapshot.sequence));
            // Keep opt-in global rejection evidence intact before narrowing fixture rows.
            snapshot
                .processes
                .retain(|row| row.identity.pid == own_pid || row.identity.pid == peer_pid);
            snapshot
                .flows
                .retain(|row| row.identity.pid == own_pid || row.identity.pid == peer_pid);
            samples.push(snapshot);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    transfer
        .join()
        .map_err(|_| "fixture transfer thread panicked")??;
    let mut totals = [(0_u64, 0_u64); 2];
    for snapshot in &samples {
        for row in &snapshot.processes {
            let index = usize::from(row.identity.pid == peer_pid);
            totals[index].0 += row.upload_bytes;
            totals[index].1 += row.download_bytes;
        }
    }
    let remaining_after_stop = lease(&mut client, false)?;
    let idle_after_stop = receive(&mut client, diagnostics)?.state == CaptureState::Idle;
    lease(&mut client, true)?;
    drop(client); // Deliberate desktop disconnect, rather than an explicit release.
    let mut observer = PipeClient::connect(PIPE_NAME, pid)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let remaining_after_disconnect = loop {
        observer.request_status()?;
        let response_deadline = Instant::now() + Duration::from_secs(2);
        let status = loop {
            if let Some(status) = observer.receive()? {
                break status;
            }
            if Instant::now() > response_deadline {
                return Err("status response timed out after disconnect".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        if status.requests == 0 || Instant::now() > deadline {
            break status.requests;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let expected = [
        (UPLOAD as u64, DOWNLOAD as u64),
        (DOWNLOAD as u64, UPLOAD as u64),
    ];
    // ETW documents `size` as packet size, so application-payload equality is an
    // observed result, not an assumed contract. Opposite endpoints must agree
    // and the deliberately asymmetric fixture must preserve direction.
    let payload_bytes_equal = totals == expected;
    let direction_and_endpoints_match = totals[0].0 > totals[0].1
        && totals[0].1 > 0
        && totals[0].0 == totals[1].1
        && totals[0].1 == totals[1].0;
    let expected_protocol = if udp {
        traffic_monitor_rs::process_monitor::Protocol::Udp
    } else {
        traffic_monitor_rs::process_monitor::Protocol::Tcp
    };
    let typed_flows_match = samples.iter().flat_map(|s| &s.flows).all(|flow| {
        flow.protocol == expected_protocol
            && flow.source.is_ipv6() == ipv6
            && flow.destination.is_ipv6() == ipv6
    }) && samples.iter().any(|s| !s.flows.is_empty());
    let passed = direction_and_endpoints_match
        && typed_flows_match
        && remaining_after_stop == 0
        && idle_after_stop
        && remaining_after_disconnect == 0
        && samples
            .iter()
            .all(|sample| sample.state == CaptureState::Available && sample.interval_ns > 0)
        && samples
            .iter()
            .flat_map(|sample| &sample.processes)
            .all(|row| row.identity.started_at_100ns.is_some());
    let rates: Vec<_> = samples.iter().flat_map(|sample| sample.processes.iter().map(move |row|
        serde_json::json!({ "session_id": sample.session_id, "sequence": sample.sequence, "pid": row.identity.pid,
            "upload_bytes_per_second": row.upload_bytes_per_second(sample.interval_ns),
            "download_bytes_per_second": row.download_bytes_per_second(sample.interval_ns) }))).collect();
    let report = serde_json::json!({ "passed": passed,"capture_verified":passed,"attribution_diagnostics_requested":diagnostics,"protocol":if udp{"UDP"}else{"TCP"},"typed_flows_match":typed_flows_match,"selected_loopback_luid":loopback.id, "ipv6": ipv6, "service_pid": pid, "client_pid": own_pid, "peer_pid": peer_pid,
        "expected_application_payload_upload_download": expected, "observed_etw_size_upload_download": totals,
        "payload_bytes_equal": payload_bytes_equal, "direction_and_endpoints_match": direction_and_endpoints_match,
        "accounting_basis": "Classic TCP/UDP PID and size properties; Send/Recv only; excludes Retransmit and Copy opcodes; each loopback endpoint belongs to its own PID; socket transport bytes, never summed as physical interface traffic",
        "requests_after_stop": remaining_after_stop,
        "idle_after_stop": idle_after_stop, "requests_after_disconnect": remaining_after_disconnect, "samples": samples, "rates": rates });
    std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
    println!(
        "network fixture passed={passed}; expected={expected:?}; observed={totals:?}; report={output}"
    );
    if !passed {
        return Err(
            "TCP acceptance failed; inspect the preserved report; no supported-byte claim was made"
                .into(),
        );
    }
    Ok(())
}
