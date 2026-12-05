//! Durable ownership proof for the one application logger, retained across service crashes.
use super::session::Properties;
use crate::diagnostics::{Event, Level, RunLog};
use crate::windows_error::win;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{
        ERROR_INVALID_PARAMETER, ERROR_WMI_INSTANCE_NOT_FOUND, FILETIME, HANDLE, WIN32_ERROR,
    },
    System::{
        Diagnostics::Etw::{
            CONTROLTRACE_HANDLE, ControlTraceW, EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP,
        },
        Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            WaitForSingleObject,
        },
    },
};
use windows_core::Owned;
use windows_strings::PCWSTR;

#[derive(Serialize, Deserialize)]
struct Record {
    pid: u32,
    created: u64,
    session_id: u64,
}
pub(super) struct Owner {
    path: PathBuf,
    session_id: u64,
}
impl Owner {
    pub(super) fn claim(path: &Path, session_id: u64, log: &mut RunLog) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let old: Record = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
                reclaim_record(&old, log, lifetime_alive, control_logger)?;
                fs::remove_file(path)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let record = Record {
            pid: std::process::id(),
            created: created(std::process::id())?,
            session_id,
        };
        // The installation's protected machine directory prevents desktop clients from replacing this proof.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(&serde_json::to_vec(&record).map_err(io::Error::other)?)?;
        file.sync_all()?;
        Ok(Self {
            path: path.to_owned(),
            session_id,
        })
    }
    pub(super) fn clear(self) {
        // Never remove evidence written by a newer owner, even if cleanup overlaps a later attempt.
        if fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
            .is_some_and(|record| {
                record.pid == std::process::id() && record.session_id == self.session_id
            })
        {
            let _ = fs::remove_file(self.path);
        }
    }
    pub(super) fn failed_start(self, log: &mut RunLog) {
        self.failed_start_with(log, control_logger);
    }
    fn failed_start_with(
        self,
        log: &mut RunLog,
        mut control: impl FnMut(&mut Properties, bool) -> WIN32_ERROR,
    ) {
        let mut properties = Properties::new(self.session_id);
        let expected = properties.value.Wnode.Guid;
        let query = control(&mut properties, false);
        let birth = fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
            .filter(|record| {
                record.pid == std::process::id() && record.session_id == self.session_id
            })
            .map(|record| record.created)
            .map_or_else(|| "unknown".to_owned(), |value| value.to_string());
        let details = format!(
            "pid={}; created={birth}; session={}; expected_guid={expected:?}; queried_guid={:?}; query_status={}",
            std::process::id(),
            self.session_id,
            properties.value.Wnode.Guid,
            query.0
        );
        let _ = log.record(Event {
            level: Level::Info,
            module: "process_monitor",
            operation: "failed_start_cleanup",
            result: if query == ERROR_WMI_INSTANCE_NOT_FOUND {
                "absent"
            } else if query.0 != 0 {
                "query_failed"
            } else if properties.value.Wnode.Guid != expected {
                "foreign_guid"
            } else {
                "queried"
            },
            windows_error: (query.0 != 0 && query != ERROR_WMI_INSTANCE_NOT_FOUND)
                .then(|| i32::try_from(query.0).ok())
                .flatten(),
            details: &details,
        });
        if query == ERROR_WMI_INSTANCE_NOT_FOUND {
            self.clear();
        } else if query.0 == 0 && properties.value.Wnode.Guid == expected {
            let _ = log.record(Event {
                level: Level::Info,
                module: "process_monitor",
                operation: "failed_start_cleanup",
                result: "attempt",
                windows_error: None,
                details: &details,
            });
            let stop = control(&mut properties, true);
            let _ = log.record(Event {
                level: if stop.0 == 0 {
                    Level::Info
                } else {
                    Level::Error
                },
                module: "process_monitor",
                operation: "failed_start_cleanup",
                result: if stop.0 == 0 { "stopped" } else { "failed" },
                windows_error: (stop.0 != 0).then(|| i32::try_from(stop.0).ok()).flatten(),
                details: &format!("{details}; stop_status={}", stop.0),
            });
            if stop.0 == 0 {
                self.clear();
            }
        } else if query.0 == 0 {
            // StartTrace failed because a different logger holds the fixed name; we own no session.
            self.clear();
        }
    }
}
fn control_logger(properties: &mut Properties, stop: bool) -> WIN32_ERROR {
    // SAFETY: fixed application logger name and owned aligned output. Callers permit STOP
    // only after proving the queried GUID and the recorded dead owner or own failed start.
    unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            PCWSTR(properties.name.as_ptr()),
            &raw mut properties.value,
            if stop {
                EVENT_TRACE_CONTROL_STOP
            } else {
                EVENT_TRACE_CONTROL_QUERY
            },
        )
    }
}
fn reclaim_record(
    old: &Record,
    log: &mut RunLog,
    alive: impl FnOnce(u32, u64) -> io::Result<bool>,
    mut control: impl FnMut(&mut Properties, bool) -> WIN32_ERROR,
) -> io::Result<()> {
    let identity = format!(
        "old_pid={}; old_created={}; old_session={}",
        old.pid, old.created, old.session_id
    );
    // Preserve the existing fail-closed lifetime check before any native logger query.
    let lifetime = alive(old.pid, old.created);
    if !matches!(lifetime, Ok(false)) {
        let _ = log.record(Event {
            level: Level::Warning,
            module: "process_monitor",
            operation: "orphan_reclaim",
            result: if lifetime.is_err() {
                "lifetime_failed"
            } else {
                "refused_live_owner"
            },
            windows_error: lifetime.as_ref().err().and_then(io::Error::raw_os_error),
            details: &identity,
        });
    }
    if lifetime? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "recorded ETW owner is still alive",
        ));
    }
    let identity = format!("{identity}; old_alive=false");
    let mut properties = Properties::new(old.session_id);
    let expected = properties.value.Wnode.Guid;
    let query = control(&mut properties, false);
    let matched = properties.value.Wnode.Guid == expected;
    let details = format!(
        "{identity}; expected_guid={expected:?}; queried_guid={:?}; query_status={}",
        properties.value.Wnode.Guid, query.0
    );
    let _ = log.record(Event {
        level: if query.0 == 0 || query == ERROR_WMI_INSTANCE_NOT_FOUND {
            Level::Info
        } else {
            Level::Error
        },
        module: "process_monitor",
        operation: "orphan_query",
        result: if query == ERROR_WMI_INSTANCE_NOT_FOUND {
            "absent"
        } else if query.0 != 0 {
            "failed"
        } else if !matched {
            "refused_guid"
        } else {
            "present"
        },
        windows_error: (query.0 != 0 && query != ERROR_WMI_INSTANCE_NOT_FOUND)
            .then(|| i32::try_from(query.0).ok())
            .flatten(),
        details: &details,
    });
    if query.0 == 0 {
        if !matched {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "ETW logger GUID does not match durable ownership record",
            ));
        }
        let _ = log.record(Event {
            level: Level::Info,
            module: "process_monitor",
            operation: "orphan_reclaim",
            result: "attempt",
            windows_error: None,
            details: &details,
        });
        let stop = control(&mut properties, true);
        let _ = log.record(Event {
            level: if stop.0 == 0 {
                Level::Info
            } else {
                Level::Error
            },
            module: "process_monitor",
            operation: "orphan_reclaim",
            result: if stop.0 == 0 { "stopped" } else { "failed" },
            windows_error: (stop.0 != 0).then(|| i32::try_from(stop.0).ok()).flatten(),
            details: &format!("{details}; stop_status={}", stop.0),
        });
        stop.ok().map_err(win)?;
    } else if query != ERROR_WMI_INSTANCE_NOT_FOUND {
        query.ok().map_err(win)?;
    }
    Ok(())
}
fn created(pid: u32) -> io::Result<u64> {
    // SAFETY: read-only query of the specified PID; this wrapper owns the resulting handle.
    let handle = unsafe {
        Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(win)?)
    };
    process_created(&handle)
}
fn process_created(handle: &Owned<HANDLE>) -> io::Result<u64> {
    let (mut birth, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: owned read-only process handle and writable FILETIME outputs.
    unsafe {
        GetProcessTimes(
            **handle,
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .map_err(win)?;
    Ok((u64::from(birth.dwHighDateTime) << 32) | u64::from(birth.dwLowDateTime))
}
fn lifetime_alive(pid: u32, birth: u64) -> io::Result<bool> {
    // SAFETY: read-only query/synchronize access to exactly the recorded PID, no mutation.
    let handle = match unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )
    } {
        // SAFETY: successful OpenProcess transferred this unique process handle.
        Ok(handle) => unsafe { Owned::new(handle) },
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(false),
        Err(error) => return Err(win(error)),
    };
    if process_created(&handle)? != birth {
        return Ok(false);
    }
    // SAFETY: zero timeout only observes the live owned process handle.
    match unsafe { WaitForSingleObject(*handle, 0) }.0 {
        258 => Ok(true),
        0 => Ok(false),
        _ => Err(win(windows_result::Error::from_thread())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::RunLog;
    use std::cell::RefCell;
    use windows::Win32::Foundation::WIN32_ERROR;

    #[test]
    fn reclaim_native_result_is_logged_after_flushed_proof_and_attempt() {
        for (code, outcome) in [(0, "stopped"), (5, "failed")] {
            let root = std::env::temp_dir().join(format!(
                "traffic-monitor-reclaim-log-{}-{code}",
                std::process::id()
            ));
            let mut log = RunLog::start_service(&root).unwrap();
            let path = log.path().to_owned();
            let old = Record {
                pid: 321,
                created: 456,
                session_id: 77,
            };
            let calls = RefCell::new(Vec::new());
            let result = reclaim_record(
                &old,
                &mut log,
                |_, _| Ok(false),
                |_, stop| {
                    calls.borrow_mut().push(stop);
                    if stop {
                        let before_stop = fs::read_to_string(&path).unwrap();
                        assert!(before_stop.contains("operation=orphan_query"));
                        assert!(before_stop.contains(
                            "operation=orphan_reclaim event=orphan_reclaim result=attempt"
                        ));
                        assert!(
                            before_stop.contains("old_pid=321; old_created=456; old_session=77")
                        );
                        WIN32_ERROR(code)
                    } else {
                        WIN32_ERROR(0)
                    }
                },
            );
            assert_eq!(result.is_ok(), code == 0);
            assert_eq!(*calls.borrow(), [false, true]);
            let contents = fs::read_to_string(path).unwrap();
            assert!(contents.contains(&format!(
                "operation=orphan_reclaim event=orphan_reclaim result={outcome}"
            )));
            assert!(contents.contains(&format!("stop_status={code}")));
            drop(log);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn lifetime_refusals_never_query_or_stop_a_logger() {
        for failed in [false, true] {
            let root = std::env::temp_dir().join(format!(
                "traffic-monitor-live-refusal-{}-{failed}",
                std::process::id()
            ));
            let mut log = RunLog::start_service(&root).unwrap();
            let old = Record {
                pid: 321,
                created: 456,
                session_id: 77,
            };
            assert!(
                reclaim_record(
                    &old,
                    &mut log,
                    |_, _| if failed {
                        Err(io::Error::from_raw_os_error(5))
                    } else {
                        Ok(true)
                    },
                    |_, _| panic!("unproven dead lifetime must not query or stop a logger")
                )
                .is_err()
            );
            let contents = fs::read_to_string(log.path()).unwrap();
            assert!(contents.contains(if failed {
                "result=lifetime_failed"
            } else {
                "result=refused_live_owner"
            }));
            assert!(!contents.contains("result=attempt"));
            drop(log);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn absent_denied_zero_and_foreign_queries_never_claim_reclamation() {
        for (code, foreign) in [(4201, 0), (5, 0), (0, 1), (0, 2)] {
            let root = std::env::temp_dir().join(format!(
                "traffic-monitor-query-refusal-{}-{code}-{foreign}",
                std::process::id()
            ));
            let mut log = RunLog::start_service(&root).unwrap();
            let old = Record {
                pid: 321,
                created: 456,
                session_id: 77,
            };
            let result = reclaim_record(
                &old,
                &mut log,
                |_, _| Ok(false),
                |properties, stop| {
                    assert!(!stop, "absent/denied/foreign query must not issue STOP");
                    if foreign != 0 {
                        properties.value.Wnode.Guid =
                            windows_core::GUID::from_u128(u128::from(foreign != 1));
                    }
                    WIN32_ERROR(code)
                },
            );
            assert_eq!(result.is_ok(), code == 4201);
            let contents = fs::read_to_string(log.path()).unwrap();
            assert!(contents.contains(if code == 4201 {
                "result=absent"
            } else if foreign != 0 {
                "result=refused_guid"
            } else {
                "result=failed"
            }));
            assert!(!contents.contains("result=attempt"));
            assert!(!contents.contains("result=stopped"));
            drop(log);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn failed_start_cleanup_records_native_result_without_changing_clear_policy() {
        for code in [0, 5] {
            let root = std::env::temp_dir().join(format!(
                "traffic-monitor-failed-cleanup-{}-{code}",
                std::process::id()
            ));
            let mut log = RunLog::start_service(&root).unwrap();
            let log_path = log.path().to_owned();
            let path = root.join("owner.json");
            fs::write(
                &path,
                serde_json::to_vec(&Record {
                    pid: std::process::id(),
                    created: 123,
                    session_id: 77,
                })
                .unwrap(),
            )
            .unwrap();
            Owner {
                path: path.clone(),
                session_id: 77,
            }
            .failed_start_with(&mut log, |_, stop| {
                if stop {
                    assert!(fs::read_to_string(&log_path).unwrap().contains(
                        "operation=failed_start_cleanup event=failed_start_cleanup result=attempt"
                    ));
                    WIN32_ERROR(code)
                } else {
                    WIN32_ERROR(0)
                }
            });
            assert_eq!(path.exists(), code != 0);
            let contents = fs::read_to_string(log_path).unwrap();
            assert!(contents.contains("created=123"));
            assert!(contents.contains(&format!("stop_status={code}")));
            drop(log);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn durable_record_never_displaces_a_live_owner_or_deletes_foreign_record() {
        let root =
            std::env::temp_dir().join(format!("traffic-monitor-owner-{}", std::process::id()));
        let mut log = RunLog::start_service(&root).unwrap();
        let path = root.join("owner.json");
        let owner = Owner::claim(&path, 77, &mut log).unwrap();
        assert_eq!(
            Owner::claim(&path, 78, &mut log).err().unwrap().kind(),
            io::ErrorKind::AlreadyExists
        );
        fs::write(
            &path,
            serde_json::to_vec(&Record {
                pid: std::process::id(),
                created: created(std::process::id()).unwrap(),
                session_id: 78,
            })
            .unwrap(),
        )
        .unwrap();
        owner.clear();
        assert!(path.exists());
        drop(log);
        fs::remove_dir_all(root).unwrap();
    }
}
