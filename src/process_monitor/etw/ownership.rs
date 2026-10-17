//! Durable ownership proof for the one application logger, retained across service crashes.
use super::Properties;
use crate::service::{Handle, win};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{ERROR_INVALID_PARAMETER, ERROR_WMI_INSTANCE_NOT_FOUND, FILETIME},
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
use windows::core::PCWSTR;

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
    pub(super) fn claim(path: &Path, session_id: u64) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let old: Record = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
                // A live owner must never be displaced, including when its PID was reused.
                if lifetime_alive(old.pid, old.created)? {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "recorded ETW owner is still alive",
                    ));
                }
                let mut properties = Properties::new(old.session_id);
                let expected = properties.value.Wnode.Guid;
                // SAFETY: query exactly our fixed logger name into owned C-aligned storage.
                let query = unsafe {
                    ControlTraceW(
                        CONTROLTRACE_HANDLE::default(),
                        PCWSTR(properties.name.as_ptr()),
                        &raw mut properties.value,
                        EVENT_TRACE_CONTROL_QUERY,
                    )
                };
                if query.0 == 0 {
                    if properties.value.Wnode.Guid != expected {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "ETW logger GUID does not match durable ownership record",
                        ));
                    }
                    // SAFETY: dead recorded owner and exact queried name/GUID prove this is our orphan.
                    unsafe {
                        ControlTraceW(
                            CONTROLTRACE_HANDLE::default(),
                            PCWSTR(properties.name.as_ptr()),
                            &raw mut properties.value,
                            EVENT_TRACE_CONTROL_STOP,
                        )
                    }
                    .ok()
                    .map_err(win)?;
                } else if query != ERROR_WMI_INSTANCE_NOT_FOUND {
                    query.ok().map_err(win)?;
                }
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
    pub(super) fn failed_start(self) {
        let mut properties = Properties::new(self.session_id);
        let expected = properties.value.Wnode.Guid;
        // SAFETY: only our fixed name is queried into owned aligned storage.
        let query = unsafe {
            ControlTraceW(
                CONTROLTRACE_HANDLE::default(),
                PCWSTR(properties.name.as_ptr()),
                &raw mut properties.value,
                EVENT_TRACE_CONTROL_QUERY,
            )
        };
        if query == ERROR_WMI_INSTANCE_NOT_FOUND {
            self.clear();
        } else if query.0 == 0 && properties.value.Wnode.Guid == expected {
            // SAFETY: the exact GUID was reserved by this start attempt's durable record.
            if unsafe {
                ControlTraceW(
                    CONTROLTRACE_HANDLE::default(),
                    PCWSTR(properties.name.as_ptr()),
                    &raw mut properties.value,
                    EVENT_TRACE_CONTROL_STOP,
                )
            }
            .0 == 0
            {
                self.clear();
            }
        } else if query.0 == 0 {
            // StartTrace failed because a different logger holds the fixed name; we own no session.
            self.clear();
        }
    }
}
fn created(pid: u32) -> io::Result<u64> {
    // SAFETY: read-only query of the specified PID; this wrapper owns the resulting handle.
    let handle =
        Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_err(win)?);
    process_created(&handle)
}
fn process_created(handle: &Handle) -> io::Result<u64> {
    let (mut birth, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: owned read-only process handle and writable FILETIME outputs.
    unsafe {
        GetProcessTimes(
            handle.0,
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
        Ok(handle) => Handle(handle),
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(false),
        Err(error) => return Err(win(error)),
    };
    if process_created(&handle)? != birth {
        return Ok(false);
    }
    // SAFETY: zero timeout only observes the live owned process handle.
    match unsafe { WaitForSingleObject(handle.0, 0) }.0 {
        258 => Ok(true),
        0 => Ok(false),
        _ => Err(win(windows::core::Error::from_thread())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durable_record_never_displaces_a_live_owner_or_deletes_foreign_record() {
        let path =
            std::env::temp_dir().join(format!("traffic-monitor-owner-{}.json", std::process::id()));
        let owner = Owner::claim(&path, 77).unwrap();
        assert_eq!(
            Owner::claim(&path, 78).err().unwrap().kind(),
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
        fs::remove_file(path).unwrap();
    }
}
