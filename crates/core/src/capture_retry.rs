//! Shared retry budget for native capture and desktop service recovery.
//! Each caller supplies monotonic times from its own recovery loop.
use std::time::Duration;

#[derive(Default)]
pub struct CaptureRetry {
    failures: u32,
    next: Duration,
    healthy_since: Option<Duration>,
}
impl CaptureRetry {
    #[must_use]
    pub fn due(&self, now: Duration) -> bool {
        now >= self.next
    }
    pub fn failed(&mut self, now: Duration) -> Duration {
        let delay = Duration::from_secs((1_u64 << self.failures.min(6)).min(60));
        self.failures = self.failures.saturating_add(1);
        self.healthy_since = None;
        self.next = now.saturating_add(delay);
        delay
    }
    pub fn healthy(&mut self, now: Duration) {
        let since = *self.healthy_since.get_or_insert(now);
        if now.saturating_sub(since) >= Duration::from_secs(60) {
            self.failures = 0;
        }
    }
    /// Ends the stable-capture window without scheduling a new attempt.
    pub fn interrupted(&mut self) {
        self.healthy_since = None;
    }
    #[must_use]
    pub fn attempt(&self) -> u32 {
        self.failures.saturating_add(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interruption_restarts_only_the_health_window() {
        let seconds = Duration::from_secs;
        let mut retry = CaptureRetry::default();
        retry.failed(seconds(0));
        retry.failed(seconds(1));
        retry.interrupted();
        assert!(!retry.due(seconds(2)));
        assert!(retry.due(seconds(3)));
        retry.healthy(seconds(3));
        retry.interrupted();
        retry.healthy(seconds(70));
        retry.healthy(seconds(129));
        assert_eq!(retry.attempt(), 3);
        retry.healthy(seconds(130));
        assert_eq!(retry.attempt(), 1);
    }

    #[test]
    fn capture_failures_back_off_and_only_stable_capture_resets_the_budget() {
        let mut retry = CaptureRetry::default();
        assert!(retry.due(Duration::ZERO));
        assert_eq!(retry.failed(Duration::ZERO), Duration::from_secs(1));
        assert!(!retry.due(Duration::from_millis(999)));
        assert!(retry.due(Duration::from_secs(1)));
        assert_eq!(retry.failed(Duration::from_secs(1)), Duration::from_secs(2));
        retry.healthy(Duration::from_secs(3));
        retry.healthy(Duration::from_secs(32));
        assert_eq!(
            retry.failed(Duration::from_secs(33)),
            Duration::from_secs(4)
        );
        for second in 34..50 {
            assert!(retry.failed(Duration::from_secs(second)) <= Duration::from_secs(60));
        }
        assert_eq!(
            retry.failed(Duration::from_secs(51)),
            Duration::from_secs(60)
        );
        retry.healthy(Duration::from_secs(111));
        retry.healthy(Duration::from_secs(171));
        assert_eq!(
            retry.failed(Duration::from_secs(172)),
            Duration::from_secs(1)
        );
    }
}
