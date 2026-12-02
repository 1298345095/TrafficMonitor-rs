//! Shared network selection, counters and native interface enumeration.
mod native;
pub use native::interfaces;

/// Shared connection choice for base monitoring and future history/ process consumers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NetworkSelection {
    #[default]
    Automatic,
    Interface(u64),
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SamplingError {
    pub message: String,
    pub windows_error: Option<i32>,
}

impl From<String> for SamplingError {
    fn from(message: String) -> Self {
        Self {
            message,
            windows_error: None,
        }
    }
}

impl From<&str> for SamplingError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl std::fmt::Display for SamplingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterfaceCounters {
    pub id: u64,
    pub name: String,
    pub connected: bool,
    pub loopback: bool,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}
