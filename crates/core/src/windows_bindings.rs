//! Committed native bindings shared by the desktop core and collector.
//!
//! API selection and regeneration live in `bindings/scm.txt` and the
//! `windows_bindings` integration test. Ordinary product builds do not run bindgen.
#[allow(
    nonstandard_style,
    unsafe_code,
    clippy::all,
    clippy::pedantic,
    reason = "unmodified windows-bindgen output; native contracts are enforced by its callers"
)]
#[rustfmt::skip]
pub mod scm;
