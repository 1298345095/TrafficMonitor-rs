use super::{DownloadAttempt, GeoSources, GeoUpdateStatus, Job, Reply, UpdateFailure, UpdatePhase};
use crate::geolocation::{GeoPaths, IpFamily, xdb::Xdb};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::SyncSender,
    },
    time::Duration,
};
const MAX_BYTES: u64 = 128 * 1024 * 1024;
fn valid(path: &Path, family: IpFamily) -> Result<(), UpdateFailure> {
    let file = File::open(path).map_err(|error| UpdateFailure::io("open database", &error))?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| UpdateFailure::io("read database", &error))?;
    Xdb::from_bytes(bytes, family)
        .map(drop)
        .map_err(|error| UpdateFailure::new("validate database", error))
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
    install_gate: &Mutex<()>,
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
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(
            super::proxy::configuration(proxy)
                .map_err(|error| UpdateFailure::io("proxy configuration", &error))?,
        )
        .ip_family(ureq::config::IpFamily::Ipv4Only)
        .timeout_connect(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(300)))
        .max_redirects(10)
        .build()
        .into();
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
        .limit(MAX_BYTES + 1)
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
        if received > MAX_BYTES {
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
    let _install = install_gate
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !current() {
        return Err(UpdateFailure::new("cancel update", "cancelled"));
    }
    fs::rename(&stage.0, path).map_err(|error| UpdateFailure::io("install database", &error))?;
    Ok(())
}
#[allow(
    clippy::too_many_lines,
    reason = "keep sequential per-family validation, fallback and install transitions together"
)]
pub(super) fn run(
    root: &Path,
    sources: &GeoSources,
    epoch: &AtomicU64,
    install_gate: &Mutex<()>,
    job: &Job,
    output: &SyncSender<Reply>,
) {
    let current = || epoch.load(Ordering::Acquire) == job.generation;
    if !current() {
        return;
    }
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
        let report = if family == IpFamily::V4 {
            &mut status.ipv4
        } else {
            &mut status.ipv6
        };
        report.database_error = valid(&path, family).err();
        report.available = report.database_error.is_none();
        report.modified = fs::metadata(&path)
            .ok()
            .and_then(|value| value.modified().ok());
        let due = report.modified.is_none_or(|mtime| {
            job.now.duration_since(mtime).unwrap_or_default()
                > Duration::from_secs(u64::from(job.settings.update_days) * 86400)
        });
        if !job.force && report.available && !due {
            report.phase = UpdatePhase::Current;
        } else {
            for source in candidates {
                if !current() {
                    return;
                }
                let report = if family == IpFamily::V4 {
                    &mut status.ipv4
                } else {
                    &mut status.ipv6
                };
                report.phase = UpdatePhase::Downloading;
                report.source = Some(source.clone());
                if output
                    .send(Reply {
                        generation: job.generation,
                        status: status.clone(),
                        installed: false,
                    })
                    .is_err()
                {
                    return;
                }
                let result = download(
                    &path,
                    family,
                    source,
                    epoch,
                    job.generation,
                    install_gate,
                    &job.settings.proxy,
                );
                if !current() {
                    return;
                }
                let report = if family == IpFamily::V4 {
                    &mut status.ipv4
                } else {
                    &mut status.ipv6
                };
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
                        if output
                            .send(Reply {
                                generation: job.generation,
                                status: status.clone(),
                                installed: true,
                            })
                            .is_err()
                        {
                            return;
                        }
                        break;
                    }
                    Err(error) => {
                        report.phase = UpdatePhase::Failed;
                        report.update_error = Some(error);
                    }
                }
            }
            let report = if family == IpFamily::V4 {
                &mut status.ipv4
            } else {
                &mut status.ipv6
            };
            if candidates.is_empty() {
                report.phase = UpdatePhase::Failed;
                report.update_error = Some(UpdateFailure::new(
                    "source selection",
                    "no database sources configured",
                ));
            }
        }
        if output
            .send(Reply {
                generation: job.generation,
                status: status.clone(),
                installed: false,
            })
            .is_err()
        {
            return;
        }
    }
    status.running = false;
    let _ = output.send(Reply {
        generation: job.generation,
        status,
        installed: false,
    });
}
