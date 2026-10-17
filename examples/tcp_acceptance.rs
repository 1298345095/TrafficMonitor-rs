//! Ordinary-permission acceptance client for an already-installed candidate service.
//! Never installs, elevates, starts/stops SCM, or uses the desktop/taskbar.
use std::{
    io::{self, BufRead, Read, Write},
    net::{TcpListener, TcpStream},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_monitor::{CaptureState, ProcessSnapshot},
    service::{self, PIPE_NAME, PipeClient, ServiceState},
};

const UPLOAD: usize = 4 * 1024 * 1024;
const DOWNLOAD: usize = 2 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;

struct Peer(Child);
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn receive(client: &mut PipeClient) -> io::Result<ProcessSnapshot> {
    client.request_snapshot()?;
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
fn peer(ipv6: bool) -> io::Result<()> {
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
#[allow(
    clippy::too_many_lines,
    reason = "bounded acceptance scenario keeps child, lease and report lifetimes together"
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().collect();
    let ipv6 = arguments.iter().any(|argument| argument == "--ipv6");
    if arguments.iter().any(|argument| argument == "--peer") {
        return Ok(peer(ipv6)?);
    }
    let output = arguments
        .iter()
        .position(|argument| argument == "--output")
        .and_then(|index| arguments.get(index + 1))
        .ok_or("pass --output <report.json>; service must already be installed and running")?;
    let pid = match service::query()? {
        ServiceState::Running { pid } => pid,
        state => return Err(format!("candidate service is not running: {state:?}").into()),
    };
    let mut client = PipeClient::connect(PIPE_NAME, pid)?;
    lease(&mut client, true)?;
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let snapshot = receive(&mut client)?;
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
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--peer")
        .creation_flags(0x0800_0000)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    if ipv6 {
        command.arg("--ipv6");
    }
    let mut child = Peer(command.spawn()?);
    let peer_pid = child.0.id();
    let mut address = String::new();
    io::BufReader::new(child.0.stdout.take().ok_or("fixture stdout missing")?)
        .read_line(&mut address)?;
    let address = address.trim().to_owned();
    let transfer = std::thread::spawn(move || -> io::Result<()> {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        stream.set_write_timeout(Some(Duration::from_secs(15)))?;
        for _ in 0..UPLOAD / CHUNK {
            stream.write_all(&vec![0x5a; CHUNK])?;
            std::thread::sleep(Duration::from_millis(40));
        }
        let mut buffer = vec![0; DOWNLOAD];
        stream.read_exact(&mut buffer)?;
        if buffer.iter().any(|byte| *byte != 0xa5) {
            return Err(io::Error::other("fixture download content mismatch"));
        }
        Ok(())
    });
    let own_pid = std::process::id();
    let mut samples = Vec::new();
    let mut previous = None;
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        let mut snapshot = receive(&mut client)?;
        if previous != Some((snapshot.session_id, snapshot.sequence)) {
            previous = Some((snapshot.session_id, snapshot.sequence));
            snapshot
                .processes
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
    let idle_after_stop = receive(&mut client)?.state == CaptureState::Idle;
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
    let passed = direction_and_endpoints_match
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
    let report = serde_json::json!({ "passed": passed, "ipv6": ipv6, "service_pid": pid, "client_pid": own_pid, "peer_pid": peer_pid,
        "expected_application_payload_upload_download": expected, "observed_etw_size_upload_download": totals,
        "payload_bytes_equal": payload_bytes_equal, "direction_and_endpoints_match": direction_and_endpoints_match,
        "accounting_basis": "TcpIp PID and size properties; TCP Send/Recv only; excludes Retransmit and Copy opcodes; each loopback endpoint belongs to its own PID; no all-process summation as physical interface traffic",
        "requests_after_stop": remaining_after_stop,
        "idle_after_stop": idle_after_stop, "requests_after_disconnect": remaining_after_disconnect, "samples": samples, "rates": rates });
    std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
    println!(
        "TCP fixture passed={passed}; expected={expected:?}; observed={totals:?}; report={output}"
    );
    if !passed {
        return Err(
            "TCP acceptance failed; inspect the preserved report; no supported-byte claim was made"
                .into(),
        );
    }
    Ok(())
}
