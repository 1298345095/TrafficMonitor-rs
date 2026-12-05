//! Validated display preferences and their versioned persistence.
//!
//! Snapshot projection lives in `display_content`; its public values remain
//! re-exported here for existing callers.
mod model;
mod store;

pub use crate::display_content::{DisplayContent, DisplayValue};
pub use model::{
    DisplaySettings, MemoryUnit, MonitorItem, MonitorItems, NativeTaskbarPosition, NetworkUnit,
};
pub use store::{LoadedSettings, SettingsError, SettingsStore};
