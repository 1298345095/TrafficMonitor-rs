//! Owned Win32 handles, local pipe transport and operating-system peer checks.
#![allow(unsafe_code, reason = "owned Windows service and pipe handles")]
#![deny(unsafe_op_in_unsafe_fn)]
use super::protocol::MAX_MESSAGE;
use std::io;
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, HANDLE, HLOCAL,
            INVALID_HANDLE_VALUE, LocalFree,
        },
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
            },
            CheckTokenMembership, PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE,
            OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION,
            SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
            GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, ImpersonateNamedPipeClient,
            PIPE_NOWAIT, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
            PeekNamedPipe, SetNamedPipeHandleState,
        },
    },
    core::{BOOL, PCWSTR, w},
};

pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
#[allow(clippy::needless_pass_by_value, reason = "Result::map_err conversion")]
pub(crate) fn win(error: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(error.code().0 & 0xffff)
}
pub(crate) struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the wrapper uniquely owns this valid kernel handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Descriptor(pub PSECURITY_DESCRIPTOR);
impl Descriptor {
    pub(crate) fn new(sddl: &str) -> io::Result<Self> {
        let value = wide(sddl);
        let mut result = PSECURITY_DESCRIPTOR::default();
        // SAFETY: source is terminated and output points to initialized storage; LocalFree owns result.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(value.as_ptr()),
                1,
                &raw mut result,
                None,
            )
        }
        .map_err(win)?;
        Ok(Self(result))
    }
}
impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: ConvertStringSecurityDescriptorToSecurityDescriptorW allocated this descriptor.
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

/// Owns one synchronous message-pipe instance. No raw handles leave this transport.
pub(super) struct Pipe(Handle);
impl Pipe {
    pub(super) fn bind(name: &str) -> io::Result<Vec<Self>> {
        let name = wide(name);
        // Interactive users may read/write, but FILE_CREATE_PIPE_INSTANCE is deliberately absent.
        let descriptor =
            Descriptor::new("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12019b;;;IU)")?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: descriptor.0.0,
            bInheritHandle: false.into(),
        };
        let mut connections = Vec::new();
        for index in 0..8 {
            let flags = PIPE_ACCESS_DUPLEX
                | if index == 0 {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    FILE_FLAGS_AND_ATTRIBUTES(0)
                };
            // SAFETY: name and security descriptor remain alive during creation; returned handle is owned.
            let pipe = unsafe {
                CreateNamedPipeW(
                    PCWSTR(name.as_ptr()),
                    flags,
                    PIPE_TYPE_MESSAGE
                        | PIPE_READMODE_MESSAGE
                        | PIPE_NOWAIT
                        | PIPE_REJECT_REMOTE_CLIENTS,
                    8,
                    u32::try_from(MAX_MESSAGE).unwrap_or(0),
                    u32::try_from(MAX_MESSAGE).unwrap_or(0),
                    0,
                    Some(&raw const attributes),
                )
            };
            if pipe == INVALID_HANDLE_VALUE {
                return Err(win(windows::core::Error::from_thread()));
            }
            connections.push(Self(Handle(pipe)));
        }
        Ok(connections)
    }

    pub(super) fn connect(name: &str, expected_pid: u32) -> io::Result<Self> {
        let name = wide(name);
        // SECURITY_IDENTIFICATION limits what a compromised server can do with the desktop token.
        // SAFETY: terminated name; unique returned handle; no overlapped I/O.
        let pipe = Handle(
            unsafe {
                CreateFileW(
                    PCWSTR(name.as_ptr()),
                    0x0012_019b,
                    FILE_SHARE_MODE(0),
                    None,
                    OPEN_EXISTING,
                    SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            }
            .map_err(win)?,
        );
        let mut pid = 0;
        // SAFETY: query uses the actual connected pipe and writable output.
        unsafe { GetNamedPipeServerProcessId(pipe.0, &raw mut pid) }.map_err(win)?;
        if expected_pid == 0 || pid != expected_pid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "unexpected collection service process",
            ));
        }
        let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
        // SAFETY: mode is valid for a message pipe and lives through the call.
        unsafe { SetNamedPipeHandleState(pipe.0, Some(&raw const mode), None, None) }
            .map_err(win)?;
        Ok(Self(pipe))
    }

    pub(super) fn accept(&self) -> io::Result<bool> {
        // SAFETY: this pipe is live, nonblocking, and has no outstanding overlapped operation.
        match unsafe { ConnectNamedPipe(self.0.0, None) } {
            Ok(()) => Ok(true),
            Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(true),
            Err(error) if error.code() == ERROR_PIPE_LISTENING.to_hresult() => Ok(false),
            Err(error) => Err(win(error)),
        }
    }

    pub(super) fn disconnect(&self) {
        // SAFETY: disconnect only this owned pipe instance; pending messages are discarded.
        let _ = unsafe { DisconnectNamedPipe(self.0.0) };
    }

    pub(super) fn interactive_peer(&self) -> Option<u32> {
        interactive_peer(self.0.0)
    }

    pub(super) fn read(&self) -> io::Result<Option<Vec<u8>>> {
        read_message(self.0.0)
    }

    pub(super) fn write(&self, bytes: &[u8]) -> io::Result<()> {
        write_message(self.0.0, bytes)
    }
}

fn interactive_peer(pipe: HANDLE) -> Option<u32> {
    let mut pid = 0;
    let mut session = 0;
    // SAFETY: both outputs are writable and pipe has a client whose message was just read.
    if unsafe { GetNamedPipeClientProcessId(pipe, &raw mut pid) }.is_err()
        || pid == 0
        || unsafe { GetNamedPipeClientSessionId(pipe, &raw mut session) }.is_err()
        || session == 0
    {
        return None;
    }
    // SAFETY: impersonation is confined to this function and unconditionally reverted below.
    if unsafe { ImpersonateNamedPipeClient(pipe) }.is_err() {
        return None;
    }
    let mut sid = PSID::default();
    let mut member = BOOL(0);
    // SAFETY: constant SID string; membership checks the impersonated token, not an asserted PID.

    unsafe {
        let parsed = ConvertStringSidToSidW(w!("S-1-5-4"), &raw mut sid).is_ok();
        let result =
            parsed && CheckTokenMembership(None, sid, &raw mut member).is_ok() && member.as_bool();
        if parsed {
            LocalFree(Some(HLOCAL(sid.0)));
        }
        // Continuing privileged work while impersonating is forbidden; terminate on OS failure.
        if RevertToSelf().is_err() {
            std::process::abort();
        }
        result.then_some(pid)
    }
}

fn read_message(pipe: HANDLE) -> io::Result<Option<Vec<u8>>> {
    let mut available = 0;
    // SAFETY: no buffer is supplied; writable output reports the first message size without consuming data.
    unsafe { PeekNamedPipe(pipe, None, 0, None, None, Some(&raw mut available)) }.map_err(win)?;
    if available == 0 {
        return Ok(None);
    }
    if available as usize > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "service message exceeds limit",
        ));
    }
    let mut frame = vec![0; available as usize];
    let mut count = 0;
    // SAFETY: buffer/count are valid writable storage; handle is synchronous and nonblocking.
    match unsafe { ReadFile(pipe, Some(&mut frame), Some(&raw mut count), None) } {
        Ok(()) if count == available => Ok(Some(frame)),
        Ok(()) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incorrect service frame length",
        )),
        Err(error) if error.code() == ERROR_NO_DATA.to_hresult() => {
            // A disconnected server endpoint also reports NO_DATA. Peek distinguishes it.
            // SAFETY: no buffer is supplied and no bytes are consumed.
            unsafe { PeekNamedPipe(pipe, None, 0, None, None, None) }.map_err(win)?;
            Ok(None)
        }
        Err(error) => Err(win(error)),
    }
}
fn write_message(pipe: HANDLE, frame: &[u8]) -> io::Result<()> {
    let mut count = 0;
    // SAFETY: frame remains valid for this synchronous nonblocking write.
    unsafe { WriteFile(pipe, Some(frame), Some(&raw mut count), None) }.map_err(win)?;
    if count as usize != frame.len() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "service pipe is full",
        ));
    }
    Ok(())
}
