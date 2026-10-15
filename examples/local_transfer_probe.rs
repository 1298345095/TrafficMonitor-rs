//! Self-owned loopback transfer evidence. Windows may omit loopback traffic from MIB counters.
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};
use traffic_monitor_rs::monitor::{BaseMonitor, NetworkSelection, SystemCounters};

fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let mut source = SystemCounters::new();
    let mut monitor = BaseMonitor::new(NetworkSelection::All);
    let initial = source.sample();
    println!("before={:?}", initial.interfaces);
    println!("first={:?}", monitor.observe(initial).network);
    thread::sleep(Duration::from_secs(1));
    let idle = monitor.observe(source.sample());
    println!("idle network={:?} cpu={:?}", idle.network, idle.cpu_percent);
    let receiver_thread = thread::spawn(move || -> io::Result<usize> {
        let (mut connection, _) = listener.accept()?;
        let mut buffer = vec![0_u8; 65536];
        let mut received = 0;
        loop {
            let count = connection.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            received += count;
        }
        Ok(received)
    });
    let mut sender = TcpStream::connect(address)?;
    let buffer = vec![0xA5_u8; 65536];
    for _ in 0..64 {
        sender.write_all(&buffer)?;
    }
    drop(sender);
    let received = receiver_thread
        .join()
        .expect("loopback receiver completed")?;
    assert_eq!(received, 4_194_304);
    thread::sleep(Duration::from_secs(1));
    let after = source.sample();
    println!(
        "local_payload_bytes={received} after={:?}",
        after.interfaces
    );
    let transfer = monitor.observe(after);
    println!(
        "transfer network={:?} cpu={:?}",
        transfer.network, transfer.cpu_percent
    );
    monitor.reset();
    println!("reset={:?}", monitor.observe(source.sample()).network);
    thread::sleep(Duration::from_secs(1));
    println!("recovery={:?}", monitor.observe(source.sample()).network);
    Ok(())
}
