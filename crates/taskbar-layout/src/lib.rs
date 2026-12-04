//! A narrow XAML layout adapter, isolated from the desktop's `WinUI` runtime.
#![allow(
    unsafe_code,
    reason = "XAML Diagnostics COM and owning-thread layout messages"
)]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod client;
mod property;
pub mod protocol;
mod session;
mod tap;
mod ui;

pub use tap::TAP_CLASS;

#[allow(warnings, unsafe_code)]
mod bindings {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}
