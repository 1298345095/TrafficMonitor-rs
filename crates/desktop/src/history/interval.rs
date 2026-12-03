//! Exact byte counts from one validated sampling interval.

/// The sequence belongs to one recorder session and increases for each new interval.
/// A missing interval is represented by `None`, independently of display rates or
/// the availability of unrelated CPU, memory, disk and GPU measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeasuredTraffic {
    pub sequence: u64,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}

#[cfg(test)]
mod tests;
