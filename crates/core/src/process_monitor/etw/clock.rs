//! Conversion between Unix display timestamps and native FILETIME event timestamps.
use std::time::{SystemTime, UNIX_EPOCH};
use windows_time::DateTime;

pub(crate) fn unix_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(0)
}
pub(super) fn filetime_now() -> i64 {
    filetime_at(SystemTime::now())
}

fn filetime_at(time: SystemTime) -> i64 {
    // Retain the existing pre-Unix clock clamp and out-of-range sentinel.
    DateTime::try_from(time.max(UNIX_EPOCH)).map_or(i64::MAX, DateTime::ticks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn native_cutoff_keeps_unix_clamp_and_subsecond_tick_precision() {
        let epoch = DateTime::UNIX_EPOCH.ticks();
        assert_eq!(filetime_at(UNIX_EPOCH), epoch);
        assert_eq!(filetime_at(UNIX_EPOCH - Duration::from_secs(1)), epoch);
        assert_eq!(
            filetime_at(UNIX_EPOCH + Duration::new(1, 123_456_789)),
            epoch + 11_234_567
        );
    }

    #[test]
    fn native_cutoff_preserves_the_last_representable_ticks() {
        let maximum = SystemTime::try_from(DateTime::MAX).unwrap();
        let tick = Duration::from_nanos(100);
        assert_eq!(filetime_at(maximum - tick), i64::MAX - 1);
        assert_eq!(filetime_at(maximum), i64::MAX);
    }
}
