//! Taskbar appearance preferences, persistence and the native theme reader.
//! Snapshot projection is implemented by `display_content`.
mod format;
mod model;
mod store;
mod theme;

pub use crate::display_content::{GraphHistory, TaskbarFrame};
pub(crate) use format::size_value;
pub use format::{FormatSettings, MemoryFormat, SpeedUnit};
pub(crate) use model::item_index;
pub use model::{Appearance, Colors, GraphSettings, ItemAppearance, TaskbarFont, TaskbarLayout};
pub use store::AppearanceStore;
pub use theme::ThemeState;
