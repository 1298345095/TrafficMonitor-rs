//! Windows service lifecycle around the shared collector.
#![allow(
    unsafe_code,
    reason = "SCM callbacks and process-owned service lifecycle"
)]
mod runtime;
mod watchdog;
pub use runtime::dispatch;
