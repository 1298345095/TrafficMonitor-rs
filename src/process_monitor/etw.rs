//! Owned system logger or read-only foreign consumer; controller rights never cross modes.
#![allow(unsafe_code, reason = "owned ETW session and callback context")]
#![deny(unsafe_op_in_unsafe_fn)]

mod attached;
mod callbacks;
mod clock;
mod collector;
mod consumer;
mod decode;
mod evidence;
mod identity;
mod ownership;
mod session;
mod state;

pub(super) use clock::unix_ms;
pub(crate) use collector::StartFailure;
pub use collector::TcpCollector;
pub use decode::{NetworkEventBytes, TcpEventBytes, decode_network_event, decode_tcp_event};
pub(crate) use state::NetworkActivity;

pub const SESSION_NAME: &str = "TrafficMonitor-rs Process TCP";

#[cfg(test)]
mod tests;
