//! Promote already-confirmed values when their feature becomes available.
//! Each module owns a feature's protection and rollback policy; none reopens legacy source files.
mod appearance;
mod desktop;
mod display;
mod floating;
mod skins;
