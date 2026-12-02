#![allow(
    unsafe_code,
    reason = "test real Windows token and named-pipe security boundaries"
)]
use traffic_monitor_core::service::{CollectionState, PipeClient, PipeServer};

#[test]
fn application_request_is_released_when_its_pipe_disconnects() {
    let name = format!(r"\\.\pipe\TrafficMonitor-rs-test-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    server.poll().unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    let status = client.receive().unwrap().unwrap();
    assert_eq!(status.state, CollectionState::Requested);
    assert_eq!(status.requests, 1);
    drop(client);
    server.poll().unwrap();
    assert_eq!(server.status().state, CollectionState::Idle);
    assert_eq!(server.status().requests, 0);
}

#[test]
fn requested_desktop_receives_session_tcp_snapshot_over_real_pipe() {
    use std::time::Duration;
    use traffic_monitor_core::process_monitor::{
        Direction, ProcessIdentity, TcpSampler, TcpTraffic,
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-tcp-snapshot-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    assert_eq!(client.receive().unwrap().unwrap().requests, 1);
    let mut sampler = TcpSampler::new(765);
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(19),
            name: "进程.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 8_192,
    });
    let mut expected = sampler.sample(Duration::from_secs(2), 1234);
    expected.selection = traffic_monitor_core::network::NetworkSelection::Automatic;
    server.publish_snapshot(expected.clone());
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    assert_eq!(client.receive_snapshot().unwrap(), Some(expected));
    client.request_collection(false).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    assert_eq!(
        client.receive_snapshot().unwrap().unwrap().state,
        traffic_monitor_core::process_monitor::CaptureState::Idle
    );
}

#[test]
fn service_location_is_machine_owned_and_registration_is_quoted() {
    let location = traffic_monitor_core::service::ServiceLocation::resolve().unwrap();
    assert!(location.executable.is_absolute());
    assert!(!location.executable.to_string_lossy().contains("AppData"));
    assert!(location.command_line().starts_with('"'));
    assert!(location.command_line().ends_with("\" --service"));
    assert!(
        location
            .diagnostics
            .to_string_lossy()
            .contains("ProgramData")
    );
}

#[test]
fn desktop_rejects_a_pipe_not_owned_by_the_expected_service_process() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-identity-{}",
        std::process::id()
    );
    let _server = PipeServer::bind(&name).unwrap();
    let error = PipeClient::connect(&name, 0)
        .err()
        .expect("unexpected peer must be rejected");
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn status_queries_do_not_start_collection_and_explicit_release_is_immediate() {
    let name = format!(r"\\.\pipe\TrafficMonitor-rs-status-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_status().unwrap();
    server.poll().unwrap();
    assert_eq!(
        client.receive().unwrap().unwrap().state,
        CollectionState::Idle
    );
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    assert_eq!(
        client.receive().unwrap().unwrap().state,
        CollectionState::Requested
    );
    client.request_collection(false).unwrap();
    server.poll().unwrap();
    assert_eq!(client.receive().unwrap().unwrap().requests, 0);
}

#[test]
fn separate_applications_own_independent_collection_requests() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-multiple-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut first = PipeClient::connect(&name, std::process::id()).unwrap();
    let mut second = PipeClient::connect(&name, std::process::id()).unwrap();
    first.request_collection(true).unwrap();
    second.request_collection(true).unwrap();
    server.poll().unwrap();
    assert_eq!(server.status().requests, 2);
    drop(first);
    server.poll().unwrap();
    assert_eq!(server.status().requests, 1);
    drop(second);
    server.poll().unwrap();
    assert_eq!(server.status().state, CollectionState::Idle);
}

#[test]
fn machine_log_works_without_desktop_user_data() {
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-machine-log-{}",
        std::process::id()
    ));
    let mut log = traffic_monitor_core::diagnostics::RunLog::start_service(&root).unwrap();
    log.normal_exit().unwrap();
    let text = std::fs::read_to_string(log.path()).unwrap();
    assert!(text.contains("module=service operation=start"));
    assert!(text.contains("module=service operation=normal_exit"));
    assert!(!root.join("settings.json").exists());
    drop(log);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_peer_without_interactive_membership_cannot_request_collection() {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
            Security::{
                Authorization::ConvertStringSidToSidW, CreateRestrictedToken,
                DISABLE_MAX_PRIVILEGE, ImpersonateLoggedOnUser, PSID, RevertToSelf,
                SID_AND_ATTRIBUTES, TOKEN_DUPLICATE, TOKEN_QUERY,
            },
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        },
        core::w,
    };
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            // SAFETY: restores this test thread after its restricted impersonation.
            unsafe {
                RevertToSelf().unwrap();
            }
        }
    }
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-restricted-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    // SAFETY: all outputs are valid; handles and SID allocation are released below.
    let mut client = unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_DUPLICATE | TOKEN_QUERY,
            &raw mut token,
        )
        .unwrap();
        let mut sid = PSID::default();
        ConvertStringSidToSidW(w!("S-1-5-4"), &raw mut sid).unwrap();
        let mut restricted = HANDLE::default();
        let result = CreateRestrictedToken(
            token,
            DISABLE_MAX_PRIVILEGE,
            Some(&[SID_AND_ATTRIBUTES {
                Sid: sid,
                Attributes: 0,
            }]),
            None,
            None,
            &raw mut restricted,
        );
        LocalFree(Some(HLOCAL(sid.0)));
        CloseHandle(token).unwrap();
        result.unwrap();
        let result = ImpersonateLoggedOnUser(restricted);
        CloseHandle(restricted).unwrap();
        result.unwrap();
        let restore = Restore;
        let client = PipeClient::connect(&name, std::process::id()).unwrap();
        drop(restore);
        client
    };
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    assert_eq!(server.status().requests, 0);
    assert!(client.receive().is_err());
}

#[test]
fn invalid_protocol_messages_are_disconnected_without_affecting_other_clients() {
    use windows::{
        Win32::{
            Foundation::CloseHandle,
            Storage::FileSystem::{
                CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING, ReadFile,
                WriteFile,
            },
        },
        core::PCWSTR,
    };
    let mut unsupported_diagnostics = vec![0; 16];
    unsupported_diagnostics[..4].copy_from_slice(b"TMR1");
    unsupported_diagnostics[4] = 3;
    unsupported_diagnostics[5] = 2;
    let mut reserved_diagnostics = unsupported_diagnostics.clone();
    reserved_diagnostics[5] = 1;
    reserved_diagnostics[6] = 1;
    for (index, frame) in [
        vec![0_u8; 15],
        vec![0; 17],
        vec![0; 16],
        unsupported_diagnostics,
        reserved_diagnostics,
    ]
    .iter()
    .enumerate()
    {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-rs-invalid-{}-{index}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let wide: Vec<_> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: actual public OS client boundary; buffer lives through synchronous write; close exactly once.
        unsafe {
            let pipe = CreateFileW(
                PCWSTR(wide.as_ptr()),
                0x0012_019b,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .unwrap();
            let mut count = 0;
            let result = WriteFile(pipe, Some(frame), Some(&raw mut count), None);
            let polled = server.poll();
            let mut response = [0; 16];
            let rejected = ReadFile(pipe, Some(&mut response), Some(&raw mut count), None)
                .expect_err("invalid requests must disconnect rather than return a snapshot");
            CloseHandle(pipe).unwrap();
            result.unwrap();
            polled.unwrap();
            assert!(
                matches!(rejected.code().0 & 0xffff, 109 | 233),
                "unexpected rejection: {rejected}"
            );
        }
        server.poll().unwrap();
        assert_eq!(server.status().requests, 0);
        let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
        client.request_collection(true).unwrap();
        server.poll().unwrap();
        assert_eq!(
            client.receive().unwrap().unwrap().state,
            CollectionState::Requested
        );
    }
}

#[test]
fn client_exit_before_accept_does_not_stop_the_service_endpoint() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-early-exit-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    drop(PipeClient::connect(&name, std::process::id()).unwrap());
    server.poll().unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_status().unwrap();
    server.poll().unwrap();
    assert_eq!(
        client.receive().unwrap().unwrap().state,
        CollectionState::Idle
    );
}
