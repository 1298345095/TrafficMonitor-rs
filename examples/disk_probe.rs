//! Ordinary-user disk evidence. Default is read-only; --load creates one bounded owned file.
#![allow(unsafe_code, reason = "read-only effective-token membership query")]
use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::monitor::{Reading, SystemDiskCounters};
use windows::Win32::Storage::FileSystem::FILE_FLAG_WRITE_THROUGH;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: read-only effective-token membership check, no caller pointers.
    let effective_admin = unsafe { windows::Win32::UI::Shell::IsUserAnAdmin() }.as_bool();
    println!(
        "{}",
        serde_json::json!({"phase":"environment","effective_admin":effective_admin,"pid":std::process::id()})
    );
    let mut source = SystemDiskCounters::new();
    record(&mut source, "prime");
    for _ in 0..3 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "background_baseline");
    }
    if std::env::args().any(|arg| arg == "--load") {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let directory = std::env::args()
            .find_map(|arg| {
                arg.strip_prefix("--load-directory=")
                    .map(std::path::PathBuf::from)
            })
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!(
                    "traffic-monitor-ticket29-{}-{stamp}",
                    std::process::id()
                ))
            });
        fs::create_dir(&directory)?;
        let directory = fs::canonicalize(directory)?;
        let file = directory.join("disk-activity.bin");
        // CreateNew prevents opening an existing file. Only this exact owned file/empty directory are removed.
        let activity = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_WRITE_THROUGH.0)
            .open(&file)?;
        println!(
            "{}",
            serde_json::json!({"phase":"load_path","file":file,"max_file_bytes":64*1024*1024,"max_seconds":10})
        );
        let load = thread::spawn(move || -> std::io::Result<_> {
            let mut activity = activity;
            let started = Instant::now();
            let mut buffer: Vec<u8> = (0..1024 * 1024_u32)
                .map(|index| index.to_le_bytes()[0].wrapping_mul(37))
                .collect();
            let mut written = 0_u64;
            let mut read = 0_u64;
            let mut position = 0_u64;
            while started.elapsed() < Duration::from_secs(10) {
                activity.seek(SeekFrom::Start(position))?;
                activity.write_all(&buffer)?;
                written += buffer.len() as u64;
                activity.seek(SeekFrom::Start(position))?;
                activity.read_exact(&mut buffer)?;
                read += buffer.len() as u64;
                position = (position + buffer.len() as u64) % (64 * 1024 * 1024);
            }
            activity.sync_data()?;
            Ok((
                written,
                read,
                activity.metadata()?.len(),
                started.elapsed().as_millis(),
            ))
        });
        for _ in 0..11 {
            thread::sleep(Duration::from_secs(1));
            record(&mut source, "bounded_activity");
        }
        let result = load
            .join()
            .map_err(|_| std::io::Error::other("load worker panicked"))?;
        let actual = fs::canonicalize(&file)?;
        if actual.parent() != Some(directory.as_path()) {
            return Err("owned file resolved outside its task directory".into());
        }
        fs::remove_file(&actual)?;
        fs::remove_dir(&directory)?;
        let (written, read, file_bytes, elapsed_ms) = result?;
        println!(
            "{}",
            serde_json::json!({"phase":"load_finished","written_bytes":written,"read_bytes":read,"file_bytes":file_bytes,"elapsed_ms":elapsed_ms,"exact_owned_file_removed":true})
        );
    }
    for _ in 0..5 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "background_after");
    }
    source.reset();
    record(&mut source, "reset");
    for _ in 0..2 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "reset_recovery");
    }
    thread::sleep(Duration::from_secs(6));
    record(&mut source, "interrupted_interval");
    for _ in 0..2 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "interval_recovery");
    }
    Ok(())
}
fn record(source: &mut SystemDiskCounters, phase: &str) {
    let counters = source.sample();
    let values: Vec<_> = std::iter::once(None).chain(counters.devices.iter().filter_map(|d| d.key.as_deref().map(Some))).map(|selected| {
        let snapshot = counters.snapshot(selected);
        let reading = match &snapshot.percent { Reading::Available(value) => serde_json::json!({"available_percent":value}), Reading::Sampling => serde_json::json!({"sampling":true}), Reading::Unavailable(error) => serde_json::json!({"unavailable":error.message,"windows_error":error.windows_error}) };
        serde_json::json!({"selection":selected,"instance":snapshot.effective_instance,"reading":reading})
    }).collect();
    let missing = counters.snapshot(Some("ticket29-intentionally-absent-hardware"));
    println!(
        "{}",
        serde_json::json!({"phase":phase,"readings":values,"devices":counters.devices.iter().map(|d| serde_json::json!({"instance":d.instance,"key":d.key,"identity_error":d.identity_error.as_ref().map(ToString::to_string)})).collect::<Vec<_>>(),"missing_selected_unavailable":matches!(missing.percent, Reading::Unavailable(_))})
    );
}
