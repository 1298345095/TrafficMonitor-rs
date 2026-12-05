use super::{
    DatabaseStamp, DownloadAttempt, GeoSources, GeoUpdateStatus, InstallState, Job, Reply,
    UpdateFailure, UpdatePhase,
};
use crate::geolocation::{
    GeoPaths, IpFamily,
    xdb::{LoadError, MAX_DATABASE_BYTES, Xdb},
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::SyncSender,
    },
    time::Duration,
};
fn valid(path: &Path, family: IpFamily) -> Result<(), UpdateFailure> {
    Xdb::open(path, family)
        .map(drop)
        .map_err(|error| match error {
            LoadError::Open(error) => UpdateFailure::io("open database", &error),
            LoadError::Read(error) => UpdateFailure::io("read database", &error),
            LoadError::Invalid(error) => UpdateFailure::new("validate database", error),
        })
}
struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn download(
    path: &Path,
    family: IpFamily,
    source: &str,
    epoch: &AtomicU64,
    generation: u64,
    install: &InstallState,
    proxy: &str,
) -> Result<(), UpdateFailure> {
    let current = || epoch.load(Ordering::Acquire) == generation;
    if !current() {
        return Err(UpdateFailure::new("cancel update", "cancelled"));
    }
    let parent = path
        .parent()
        .ok_or_else(|| UpdateFailure::new("database path", "database path has no parent"))?;
    fs::create_dir_all(parent)
        .map_err(|error| UpdateFailure::io("create database directory", &error))?;
    let stage = parent.join(format!(
        "trafficmonitor-geodb-{}-{}-{generation}.part",
        family.name(),
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&stage)
        .map_err(|error| UpdateFailure::io("create staging file", &error))?;
    let stage = Staging(stage);
    let agent = super::transport::agent(proxy, Duration::from_secs(60), Duration::from_secs(300))
        .map_err(|error| UpdateFailure::io("proxy configuration", &error))?;
    if !current() {
        return Err(UpdateFailure::new("cancel update", "cancelled"));
    }
    let mut response = agent.get(source).call().map_err(|error| UpdateFailure {
        operation: "HTTP request",
        windows_error: if let ureq::Error::Io(error) = &error {
            error.raw_os_error()
        } else {
            None
        },
        message: error.to_string(),
    })?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(MAX_DATABASE_BYTES + 1)
        .reader();
    let mut buffer = [0; 16 * 1024];
    let mut received = 0_u64;
    loop {
        if !current() {
            return Err(UpdateFailure::new("cancel update", "cancelled"));
        }
        let length = reader
            .read(&mut buffer)
            .map_err(|error| UpdateFailure::io("read response", &error))?;
        if !current() {
            return Err(UpdateFailure::new("cancel update", "cancelled"));
        }
        if length == 0 {
            break;
        }
        received += u64::try_from(length).expect("bounded read length");
        if received > MAX_DATABASE_BYTES {
            return Err(UpdateFailure::new(
                "read response",
                "database exceeds 128 MiB",
            ));
        }
        file.write_all(&buffer[..length])
            .map_err(|error| UpdateFailure::io("write staging file", &error))?;
    }
    file.sync_all()
        .map_err(|error| UpdateFailure::io("flush staging file", &error))?;
    drop(file);
    valid(&stage.0, family)?;
    let stamp = DatabaseStamp::read(&stage.0)
        .map_err(|error| UpdateFailure::io("inspect staging file", &error))?;
    let mut files = install
        .gate
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !current() {
        return Err(UpdateFailure::new("cancel update", "cancelled"));
    }
    fs::rename(&stage.0, path).map_err(|error| UpdateFailure::io("install database", &error))?;
    *files.slot(family) = Some(stamp);
    install.revision.fetch_add(1, Ordering::Release);
    install.committed.fetch_add(1, Ordering::Release);
    Ok(())
}
pub(super) fn run(
    root: &Path,
    sources: &GeoSources,
    epoch: &AtomicU64,
    install: &InstallState,
    job: &Job,
    output: &SyncSender<Reply>,
) {
    let current = || epoch.load(Ordering::Acquire) == job.generation;
    if !current() {
        return;
    }
    let publish = |status| {
        output
            .send(Reply {
                generation: job.generation,
                status,
            })
            .is_ok()
    };
    let paths = GeoPaths::in_root(root);
    let mut status = GeoUpdateStatus {
        running: true,
        ..GeoUpdateStatus::default()
    };
    for (family, path, candidates) in [
        (IpFamily::V4, paths.ipv4, &sources.ipv4),
        (IpFamily::V6, paths.ipv6, &sources.ipv6),
    ] {
        if !current() {
            return;
        }
        let report = status.family_mut(family);
        report.database_error = valid(&path, family).err();
        report.available = report.database_error.is_none();
        report.modified = fs::metadata(&path)
            .ok()
            .and_then(|value| value.modified().ok());
        if let Ok(stamp) = DatabaseStamp::read(&path) {
            install.observe(family, stamp);
        }
        let due = report.modified.is_none_or(|mtime| {
            job.now.duration_since(mtime).unwrap_or_default()
                > Duration::from_secs(u64::from(job.settings.update_days) * 86400)
        });
        if !job.force && report.available && !due {
            report.phase = UpdatePhase::Current;
        } else if candidates.is_empty() {
            report.phase = UpdatePhase::Failed;
            report.update_error = Some(UpdateFailure::new(
                "source selection",
                "no database sources configured",
            ));
        } else {
            for source in candidates {
                if !current() {
                    return;
                }
                let report = status.family_mut(family);
                report.phase = UpdatePhase::Downloading;
                report.source = Some(source.clone());
                if !publish(status.clone()) {
                    return;
                }
                let result = download(
                    &path,
                    family,
                    source,
                    epoch,
                    job.generation,
                    install,
                    &job.settings.proxy,
                );
                if !current() {
                    return;
                }
                let report = status.family_mut(family);
                report.attempts.push(DownloadAttempt {
                    source: source.clone(),
                    error: result.as_ref().err().cloned(),
                });
                match result {
                    Ok(()) => {
                        report.phase = UpdatePhase::Updated;
                        report.available = true;
                        report.database_error = None;
                        report.update_error = None;
                        report.modified = fs::metadata(&path)
                            .ok()
                            .and_then(|value| value.modified().ok());
                        break;
                    }
                    Err(error) => {
                        report.phase = UpdatePhase::Failed;
                        report.update_error = Some(error);
                    }
                }
            }
        }
        if !publish(status.clone()) {
            return;
        }
    }
    status.running = false;
    publish(status);
}
