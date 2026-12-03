//! One sequential overlapped operation per service endpoint; no completion threads.
use super::{Descriptor, interactive_peer, wide, win};
use crate::{process_monitor::fixture_provenance::MAX_REQUEST_BYTES, service::protocol::MAX_MESSAGE};
use std::{cell::UnsafeCell, io};
use windows::Win32::{
    Foundation::{
        ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_PIPE_CONNECTED, HANDLE,
        INVALID_HANDLE_VALUE,
    },
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES,
        PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    },
    System::{
        IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
        },
        Threading::{CreateEventW, ResetEvent},
    },
};
use windows_core::Owned;
use windows_strings::PCWSTR;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Idle,
    Connect,
    Read,
    Write,
}

struct Operation {
    overlapped: OVERLAPPED,
    transferred: u32,
}

/// The owner completes connect/read/write in order before starting the next operation.
/// Heap storage remains valid while Windows holds its addresses, including during cancellation.
pub(in crate::service) struct ServerPipe {
    handle: Owned<HANDLE>,
    event: Owned<HANDLE>,
    operation: Box<UnsafeCell<Operation>>,
    pending: Pending,
    buffer: Vec<u8>,
}

impl ServerPipe {
    pub(in crate::service) fn bind(name: &str) -> io::Result<Vec<Self>> {
        Self::bind_with_buffer_size(name, u32::try_from(MAX_MESSAGE).unwrap_or(0))
    }

    fn bind_with_buffer_size(name: &str, buffer_size: u32) -> io::Result<Vec<Self>> {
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
                | FILE_FLAG_OVERLAPPED
                | if index == 0 {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    FILE_FLAGS_AND_ATTRIBUTES(0)
                };
            // SAFETY: name and security descriptor live through creation; the handle is owned below.
            let handle = unsafe {
                CreateNamedPipeW(
                    PCWSTR(name.as_ptr()),
                    flags,
                    PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
                    8,
                    buffer_size,
                    buffer_size,
                    0,
                    Some(&raw const attributes),
                )
            };
            if handle == INVALID_HANDLE_VALUE {
                return Err(win(windows_result::Error::from_thread()));
            }
            // SAFETY: successful creation returns one unique handle, including on later error paths.
            let handle = unsafe { Owned::new(handle) };
            // SAFETY: unnamed, manual-reset event; this endpoint owns and closes the successful handle.
            let event = unsafe { Owned::new(CreateEventW(None, true, false, None).map_err(win)?) };
            connections.push(Self {
                operation: Box::new(UnsafeCell::new(Operation {
                    overlapped: OVERLAPPED {
                        hEvent: *event,
                        ..OVERLAPPED::default()
                    },
                    transferred: 0,
                })),
                handle,
                event,
                pending: Pending::Idle,
                buffer: Vec::new(),
            });
        }
        Ok(connections)
    }

    pub(in crate::service) fn accept(&mut self) -> io::Result<bool> {
        if self.pending == Pending::Idle {
            self.prepare()?;
            self.pending = Pending::Connect;
            // SAFETY: stable OVERLAPPED/event belong to this endpoint until completion or rundown.
            let result = unsafe { ConnectNamedPipe(*self.handle, Some(self.overlapped())) };
            if result
                .as_ref()
                .is_err_and(|error| error.code() == ERROR_PIPE_CONNECTED.to_hresult())
            {
                // A client may connect between CreateNamedPipeW and ConnectNamedPipe.
                self.pending = Pending::Idle;
                return Ok(true);
            }
            if self.started(result)? {
                self.pending = Pending::Idle;
                return Ok(true);
            }
        } else if self.pending != Pending::Connect {
            return Err(busy());
        }
        if self.completion()?.is_none() {
            return Ok(false);
        }
        self.pending = Pending::Idle;
        Ok(true)
    }

    pub(in crate::service) fn read(&mut self) -> io::Result<Option<Vec<u8>>> {
        if self.pending == Pending::Idle {
            self.prepare()?;
            // Normal requests are 16 bytes; the largest valid fixture request is 4096 bytes.
            self.buffer = vec![0; MAX_REQUEST_BYTES];
            self.pending = Pending::Read;
            let overlapped = self.overlapped();
            let transferred = self.transferred();
            // SAFETY: the buffer allocation and OVERLAPPED remain untouched while Windows owns them.
            let result = unsafe {
                ReadFile(
                    *self.handle,
                    Some(&mut self.buffer),
                    Some(transferred),
                    Some(overlapped),
                )
            };
            if self.started(result)? {
                // SAFETY: synchronous success has finished writing the owned count and buffer.
                return self.finish_read(unsafe { *transferred }).map(Some);
            }
        } else if self.pending != Pending::Read {
            return Err(busy());
        }
        let Some(count) = self.completion()? else {
            return Ok(None);
        };
        self.finish_read(count).map(Some)
    }

    fn finish_read(&mut self, count: u32) -> io::Result<Vec<u8>> {
        self.pending = Pending::Idle;
        if count == 0 || count as usize > self.buffer.len() {
            self.buffer = Vec::new();
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "incorrect service frame length",
            ));
        }
        self.buffer.truncate(count as usize);
        Ok(std::mem::take(&mut self.buffer))
    }

    /// Transfers ownership until completion. `true` means the entire frame was written.
    pub(in crate::service) fn start_write(&mut self, frame: Vec<u8>) -> io::Result<bool> {
        if self.pending != Pending::Idle {
            return Err(busy());
        }
        if frame.is_empty() || frame.len() > MAX_MESSAGE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid service frame length",
            ));
        }
        self.prepare()?;
        self.buffer = frame;
        self.pending = Pending::Write;
        let transferred = self.transferred();
        // SAFETY: owned frame and OVERLAPPED stay at stable addresses until write completion/rundown.
        let result = unsafe {
            WriteFile(
                *self.handle,
                Some(&self.buffer),
                Some(transferred),
                Some(self.overlapped()),
            )
        };
        if self.started(result)? {
            // SAFETY: synchronous success has finished writing the owned byte count.
            return self.finish_write(unsafe { *transferred });
        }
        self.poll_write()
    }

    pub(in crate::service) fn poll_write(&mut self) -> io::Result<bool> {
        if self.pending != Pending::Write {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no service write is pending",
            ));
        }
        let Some(count) = self.completion()? else {
            return Ok(false);
        };
        self.finish_write(count)
    }

    fn finish_write(&mut self, count: u32) -> io::Result<bool> {
        self.pending = Pending::Idle;
        let expected = self.buffer.len();
        self.buffer = Vec::new();
        if count as usize != expected {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "incomplete service frame write",
            ));
        }
        Ok(true)
    }

    pub(in crate::service) fn interactive_peer(&self) -> Option<u32> {
        interactive_peer(*self.handle)
    }

    pub(in crate::service) fn disconnect(&mut self) {
        self.cancel();
        // SAFETY: pending operations are complete; disconnect discards only this client's messages.
        let _ = unsafe { DisconnectNamedPipe(*self.handle) };
    }

    fn prepare(&self) -> io::Result<()> {
        // SAFETY: called only while Idle; previous I/O has completed, so its storage may be reused.
        unsafe {
            ResetEvent(*self.event).map_err(win)?;
            *self.operation.get() = Operation {
                overlapped: OVERLAPPED {
                    hEvent: *self.event,
                    ..OVERLAPPED::default()
                },
                transferred: 0,
            };
        }
        Ok(())
    }

    fn overlapped(&self) -> *mut OVERLAPPED {
        // SAFETY: raw field projection retains the stable allocation without borrowing pending data.
        unsafe { &raw mut (*self.operation.get()).overlapped }
    }

    fn transferred(&self) -> *mut u32 {
        // SAFETY: storage is owned with OVERLAPPED and survives every asynchronous path.
        unsafe { &raw mut (*self.operation.get()).transferred }
    }

    fn started(&mut self, result: windows_result::Result<()>) -> io::Result<bool> {
        match result {
            Ok(()) => Ok(true),
            Err(error) if error.code() == ERROR_IO_PENDING.to_hresult() => Ok(false),
            Err(error) => {
                self.pending = Pending::Idle;
                self.buffer = Vec::new();
                Err(operation_error(error))
            }
        }
    }

    fn completion(&mut self) -> io::Result<Option<u32>> {
        let mut count = 0;
        // SAFETY: the same live handle/OVERLAPPED initiated the operation; querying never waits.
        match unsafe {
            GetOverlappedResult(*self.handle, self.overlapped(), &raw mut count, false)
        } {
            Ok(()) => Ok(Some(count)),
            Err(error) if error.code() == ERROR_IO_INCOMPLETE.to_hresult() => Ok(None),
            Err(error) => {
                self.pending = Pending::Idle;
                self.buffer = Vec::new();
                Err(operation_error(error))
            }
        }
    }

    fn cancel(&mut self) {
        if self.pending == Pending::Idle {
            return;
        }
        // SAFETY: both addresses remain alive. CancelIoEx may race with normal completion;
        // GetOverlappedResult waits for either outcome before buffer/event/OVERLAPPED can be freed.
        unsafe {
            let _ = CancelIoEx(*self.handle, Some(self.overlapped()));
            let mut count = 0;
            let _ = GetOverlappedResult(*self.handle, self.overlapped(), &raw mut count, true);
        }
        self.pending = Pending::Idle;
        self.buffer = Vec::new();
    }
}

impl Drop for ServerPipe {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn busy() -> io::Error {
    io::Error::new(
        io::ErrorKind::WouldBlock,
        "another service pipe operation is pending",
    )
}

#[allow(clippy::needless_pass_by_value, reason = "Win32 error conversion")]
fn operation_error(error: windows_result::Error) -> io::Error {
    if error.code() == ERROR_MORE_DATA.to_hresult() {
        io::Error::new(io::ErrorKind::InvalidData, "service request exceeds limit")
    } else {
        win(error)
    }
}

#[cfg(test)]
mod tests;
