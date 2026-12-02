//! Optional machine collector. Explicit UI actions own SCM configuration;
//! clients and the collector share a bounded, authenticated collection protocol.
#![allow(unsafe_code, reason = "owned Windows service and pipe handles")]
#![deny(unsafe_op_in_unsafe_fn)]

mod client;
mod installation;
mod intervals;
mod lease;
mod native;
mod protocol;
mod recovery;
pub use recovery::CaptureRetry;
mod server;
mod snapshot;

pub use client::PipeClient;
pub use installation::{ServiceAction, ServiceLocation, ServiceState, manage, query};
pub use intervals::IntervalBatch;
pub use protocol::{CollectionState, CollectionStatus};
pub use server::PipeServer;

// The native capture adapters share the existing owned kernel-handle boundary.
pub(crate) use native::{Handle, win};

pub const PIPE_NAME: &str = r"\\.\pipe\TrafficMonitor-rs.Collection.v1";

pub const SERVICE_NAME: windows::core::PCWSTR = windows::core::w!("TrafficMonitorRsCollector");
