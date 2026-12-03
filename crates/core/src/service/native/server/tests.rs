use super::*;
use crate::service::native::Pipe;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::System::Pipes::SetNamedPipeHandleState;

const TIMEOUT: Duration = Duration::from_secs(3);
static NEXT_NAME: AtomicUsize = AtomicUsize::new(0);

fn endpoint(buffer_size: u32) -> (String, ServerPipe) {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-overlapped-{}-{}",
        std::process::id(),
        NEXT_NAME.fetch_add(1, Ordering::Relaxed),
    );
    let mut pipes = ServerPipe::bind_with_buffer_size(&name, buffer_size).unwrap();
    assert_eq!(pipes.len(), 8);
    let pipe = pipes.remove(0);
    (name, pipe)
}

fn wait<T>(mut poll: impl FnMut() -> io::Result<Option<T>>) -> T {
    let until = Instant::now() + TIMEOUT;
    loop {
        if let Some(value) = poll().unwrap() {
            return value;
        }
        assert!(Instant::now() < until, "overlapped operation did not complete");
        thread::sleep(Duration::from_millis(1));
    }
}

fn accept(pipe: &mut ServerPipe) {
    wait(|| pipe.accept().map(|ready| ready.then_some(())));
}

#[test]
fn early_connection_and_ready_messages_complete_in_one_call() {
    let (name, mut server) = endpoint(u32::try_from(MAX_MESSAGE).unwrap());
    let client = Pipe::connect(&name, std::process::id()).unwrap();
    assert!(
        server.accept().unwrap(),
        "already connected is immediate success"
    );
    client.write(b"first request").unwrap();
    assert_eq!(server.read().unwrap().unwrap(), b"first request");
    assert!(server.start_write(b"whole reply".to_vec()).unwrap());
    assert_eq!(client.read().unwrap().unwrap(), b"whole reply");
}

#[test]
fn pending_connect_and_read_keep_message_boundaries() {
    let (name, mut server) = endpoint(u32::try_from(MAX_MESSAGE).unwrap());
    assert!(!server.accept().unwrap());
    assert!(!server.accept().unwrap());
    let client = Pipe::connect(&name, std::process::id()).unwrap();
    accept(&mut server);
    assert!(server.read().unwrap().is_none());
    assert!(server.read().unwrap().is_none());
    client.write(b"first").unwrap();
    client.write(b"second message").unwrap();
    assert_eq!(wait(|| server.read()), b"first");
    assert_eq!(server.read().unwrap().unwrap(), b"second message");
    assert!(server.read().unwrap().is_none());
}

#[test]
fn canceled_connect_and_read_allow_reusing_the_same_instance() {
    let (name, mut server) = endpoint(u32::try_from(MAX_MESSAGE).unwrap());
    assert!(!server.accept().unwrap());
    server.disconnect();
    let client = Pipe::connect(&name, std::process::id()).unwrap();
    accept(&mut server);
    assert!(server.read().unwrap().is_none());
    server.disconnect();
    assert!(client.read().is_err());
    drop(client);

    let replacement = Pipe::connect(&name, std::process::id()).unwrap();
    accept(&mut server);
    replacement.write(b"replacement request").unwrap();
    assert_eq!(wait(|| server.read()), b"replacement request");
    assert!(server.start_write(b"replacement reply".to_vec()).unwrap());
    assert_eq!(replacement.read().unwrap().unwrap(), b"replacement reply");
}

fn blocking_reply(client: &Pipe) -> Vec<u8> {
    let mode = PIPE_READMODE_MESSAGE;
    let mut bytes = vec![0; MAX_MESSAGE];
    let mut count = 0;
    // SAFETY: test-only synchronous client; both outputs remain valid throughout the blocking read.
    // The test runs it on a client thread, keeping the server completion deadline bounded.
    unsafe {
        SetNamedPipeHandleState(*client.0, Some(&raw const mode), None, None).unwrap();
        ReadFile(*client.0, Some(&mut bytes), Some(&raw mut count), None).unwrap();
    }
    bytes.truncate(count as usize);
    bytes
}

#[test]
fn slow_reader_completes_a_write_only_after_the_whole_frame() {
    // A deliberately small native quota makes the maximum-size reply require a reader.
    let (name, mut server) = endpoint(4096);
    let (connected, ready) = mpsc::channel();
    let (read, begin_read) = mpsc::channel();
    let (reply, received) = mpsc::channel();
    let client = thread::spawn(move || {
        let client = Pipe::connect(&name, std::process::id()).unwrap();
        connected.send(()).unwrap();
        begin_read.recv_timeout(TIMEOUT).unwrap();
        reply.send(blocking_reply(&client)).unwrap();
    });
    ready.recv_timeout(TIMEOUT).unwrap();
    accept(&mut server);
    let expected = vec![0x6a; MAX_MESSAGE];
    assert!(!server.start_write(expected.clone()).unwrap());
    assert!(!server.poll_write().unwrap());
    assert_eq!(
        server
            .start_write(b"must not replace pending data".to_vec())
            .unwrap_err()
            .kind(),
        io::ErrorKind::WouldBlock,
    );
    read.send(()).unwrap();
    assert_eq!(received.recv_timeout(TIMEOUT).unwrap(), expected);
    wait(|| server.poll_write().map(|complete| complete.then_some(())));
    client.join().unwrap();
}

#[test]
fn disconnect_and_drop_cancel_pending_writes_before_releasing_storage() {
    for disconnect in [false, true] {
        let (name, mut server) = endpoint(4096);
        let client = Pipe::connect(&name, std::process::id()).unwrap();
        accept(&mut server);
        assert!(!server.start_write(vec![0x45; MAX_MESSAGE]).unwrap());
        if disconnect {
            server.disconnect();
            assert!(client.read().is_err());
            drop(client);
            let replacement = Pipe::connect(&name, std::process::id()).unwrap();
            accept(&mut server);
            replacement.write(b"after cancellation").unwrap();
            assert_eq!(wait(|| server.read()), b"after cancellation");
        } else {
            drop(server);
            drop(client);
            // All native handles and pending storage were retired, so first-instance bind succeeds.
            assert_eq!(ServerPipe::bind(&name).unwrap().len(), 8);
        }
    }
}

#[test]
fn the_largest_request_is_read_and_an_oversized_message_is_rejected() {
    let (name, mut server) = endpoint(u32::try_from(MAX_MESSAGE).unwrap());
    let client = Pipe::connect(&name, std::process::id()).unwrap();
    accept(&mut server);
    let request = vec![0x3c; MAX_REQUEST_BYTES];
    client.write(&request).unwrap();
    assert_eq!(wait(|| server.read()), request);
    client.write(&vec![0x3c; MAX_REQUEST_BYTES + 1]).unwrap();
    assert_eq!(server.read().unwrap_err().kind(), io::ErrorKind::InvalidData);
    server.disconnect();
    assert!(client.read().is_err());
}
