//! Collection v1 wire format. Only this module assigns command bytes and frame offsets.
use crate::monitor::NetworkSelection;
use std::io;

pub(super) const FRAME: usize = 16;
pub(super) const MAX_MESSAGE: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionState {
    Idle,
    Requested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionStatus {
    pub state: CollectionState,
    pub requests: u32,
    /// Shared collector cadence: the fastest requested period wins among active leases.
    pub refresh_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    Status,
    Collection(bool),
    Snapshot {
        diagnostics: bool,
    },
    SelectNetwork {
        selection: NetworkSelection,
        changed: bool,
    },
    Refresh(u32),
    Intervals,
}

pub(super) fn valid_refresh_ms(milliseconds: u32) -> bool {
    (100..=2000).contains(&milliseconds)
}

impl Request {
    pub(super) fn encode(self) -> io::Result<[u8; FRAME]> {
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMR1");
        match self {
            Self::Status => {}
            Self::Collection(requested) => frame[4] = if requested { 1 } else { 2 },
            Self::Snapshot { diagnostics } => {
                frame[4] = 3;
                frame[5] = u8::from(diagnostics);
            }
            Self::SelectNetwork { selection, changed } => {
                frame[4] = 4;
                frame[6] = u8::from(changed);
                match selection {
                    NetworkSelection::Automatic => {}
                    NetworkSelection::Interface(id) => {
                        frame[5] = 1;
                        frame[8..16].copy_from_slice(&id.to_le_bytes());
                    }
                    NetworkSelection::All => frame[5] = 2,
                }
            }
            Self::Refresh(milliseconds) => {
                if !valid_refresh_ms(milliseconds) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "process refresh must be 100..2000 ms",
                    ));
                }
                frame[4] = 5;
                frame[8..12].copy_from_slice(&milliseconds.to_le_bytes());
            }
            Self::Intervals => frame[4] = 6,
        }
        Ok(frame)
    }

    pub(super) fn decode(bytes: &[u8]) -> io::Result<Self> {
        let frame = frame(bytes)?;
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid service request");
        let request = match frame[4] {
            0 => Self::Status,
            1 => Self::Collection(true),
            2 => Self::Collection(false),
            3 => Self::Snapshot {
                diagnostics: frame[5] != 0,
            },
            4 => Self::SelectNetwork {
                selection: match frame[5] {
                    0 => NetworkSelection::Automatic,
                    1 => NetworkSelection::Interface(u64::from_le_bytes(
                        frame[8..16].try_into().unwrap_or_default(),
                    )),
                    2 => NetworkSelection::All,
                    _ => return Err(invalid()),
                },
                changed: frame[6] != 0,
            },
            5 => Self::Refresh(u32::from_le_bytes(
                frame[8..12].try_into().unwrap_or_default(),
            )),
            6 => Self::Intervals,
            _ => return Err(invalid()),
        };
        // Comparing with the canonical encoding validates the magic, boolean values,
        // reserved bytes and command-specific payload using the same wire definition.
        if request.encode().map_err(|_| invalid())? != frame {
            return Err(invalid());
        }
        Ok(request)
    }
}

impl CollectionStatus {
    pub(super) fn encode(self) -> [u8; FRAME] {
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMS1");
        frame[4] = u8::from(self.state == CollectionState::Requested);
        frame[8..12].copy_from_slice(&self.requests.to_le_bytes());
        frame[12..16].copy_from_slice(&self.refresh_ms.to_le_bytes());
        frame
    }

    pub(super) fn decode(bytes: &[u8]) -> io::Result<Self> {
        let frame = frame(bytes)?;
        let refresh_ms = u32::from_le_bytes(frame[12..16].try_into().unwrap_or_default());
        if frame[..4] != *b"TMS1"
            || frame[4] > 1
            || frame[5..8] != [0; 3]
            || (refresh_ms != 0 && !valid_refresh_ms(refresh_ms))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid service response",
            ));
        }
        Ok(Self {
            state: if frame[4] == 0 {
                CollectionState::Idle
            } else {
                CollectionState::Requested
            },
            requests: u32::from_le_bytes(frame[8..12].try_into().unwrap_or_default()),
            refresh_ms,
        })
    }
}

fn frame(bytes: &[u8]) -> io::Result<[u8; FRAME]> {
    bytes
        .try_into()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "incorrect service frame length"))
}

#[cfg(test)]
mod tests;
