//! Whole-machine CPU usage choice; PDH stays on the base sampling thread.
use super::{CpuCounters, Reading, SamplingError, pdh::CounterQuery};
use std::time::{Duration, Instant};

const COUNTER_PATH: &str = r"\Processor Information(_Total)\% Processor Utility";
const MAX_SAMPLE_GAP: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuUsageMethod {
    #[default]
    CpuTime,
    Pdh,
}

impl CpuUsageMethod {
    pub const ALL: [Self; 2] = [Self::CpuTime, Self::Pdh];

    #[must_use]
    pub fn label(self) -> &'static str {
        crate::localization::text(match self {
            Self::CpuTime => "ui.cpu_time",
            Self::Pdh => "PDH",
        })
    }
}

/// The system-time counters use consecutive base samples regardless of the selected interface.
pub(super) struct CpuTime {
    previous: Option<(Duration, CpuCounters)>,
}

impl CpuTime {
    pub(super) const fn new() -> Self {
        Self { previous: None }
    }

    pub(super) fn observe(
        &mut self,
        elapsed: Duration,
        counters: Result<CpuCounters, SamplingError>,
    ) -> Reading<f64> {
        let current = match counters {
            Ok(current) => current,
            Err(error) => {
                self.previous = None;
                return Reading::Unavailable(error);
            }
        };
        let previous = self.previous.replace((elapsed, current));
        let usage = previous.and_then(|(at, old)| {
            let interval = elapsed.checked_sub(at)?;
            if interval.is_zero() || interval > MAX_SAMPLE_GAP {
                return None;
            }
            let total = current
                .kernel
                .checked_sub(old.kernel)?
                .checked_add(current.user.checked_sub(old.user)?)?;
            let busy = total.checked_sub(current.idle.checked_sub(old.idle)?)?;
            #[allow(
                clippy::cast_precision_loss,
                reason = "percentage is an approximate display value"
            )]
            (total > 0).then(|| 100.0 * busy as f64 / total as f64)
        });
        usage.map_or(Reading::Sampling, Reading::Available)
    }
}

#[derive(Default)]
pub(super) struct CpuUsage {
    method: CpuUsageMethod,
    query: Option<CounterQuery>,
    previous: Option<Instant>,
}

impl CpuUsage {
    pub(super) fn select(&mut self, method: CpuUsageMethod) {
        if self.method != method {
            self.reset();
            self.method = method;
        }
    }

    pub(super) fn reset(&mut self) {
        self.query = None;
        self.previous = None;
    }

    /// CPU time is sampled continuously, so a failed PDH query can fall back without
    /// mixing counter baselines or interrupting network/history collection.
    pub(super) fn sample(&mut self, cpu_time: Reading<f64>) -> Reading<f64> {
        if self.method == CpuUsageMethod::CpuTime {
            return cpu_time;
        }
        if self
            .previous
            .is_some_and(|at| at.elapsed() > MAX_SAMPLE_GAP)
        {
            self.reset();
        }
        self.previous = Some(Instant::now());
        let Some(query) = self.query.as_ref() else {
            return match CounterQuery::open(COUNTER_PATH) {
                Ok(query) => {
                    self.query = Some(query);
                    Reading::Sampling
                }
                Err(_) => cpu_time,
            };
        };
        if let Ok(percent) = query.sample()
            && percent.is_finite()
            && percent >= 0.0
        {
            // Processor Utility can exceed 100 with turbo boost.
            Reading::Available(percent.min(100.0))
        } else {
            self.query = None;
            cpu_time
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdh_switch_failure_and_reset_use_fresh_native_baselines() {
        let mut usage = CpuUsage::default();
        assert_eq!(
            usage.sample(Reading::Available(23.0)),
            Reading::Available(23.0)
        );
        assert!(usage.query.is_none());
        usage.select(CpuUsageMethod::Pdh);
        assert_eq!(usage.sample(Reading::Available(23.0)), Reading::Sampling);
        std::thread::sleep(Duration::from_secs(1));
        usage.select(CpuUsageMethod::Pdh); // Reapplying unrelated settings must retain the baseline.
        assert!(
            matches!(usage.sample(Reading::Unavailable("CPU time unavailable".into())), Reading::Available(v) if (0.0..=100.0).contains(&v))
        );
        let query = usage.query.as_ref().expect("PDH query must remain active");
        query.invalidate_counter();
        assert_eq!(
            usage.sample(Reading::Available(37.0)),
            Reading::Available(37.0)
        );
        assert!(usage.query.is_none());
        assert_eq!(usage.sample(Reading::Available(37.0)), Reading::Sampling);
        usage.previous = Some(
            Instant::now()
                .checked_sub(MAX_SAMPLE_GAP + Duration::from_secs(1))
                .unwrap(),
        );
        assert_eq!(usage.sample(Reading::Available(37.0)), Reading::Sampling);
        usage.reset();
        assert_eq!(usage.sample(Reading::Available(37.0)), Reading::Sampling);
        usage.select(CpuUsageMethod::CpuTime);
        assert!(usage.query.is_none());
        assert_eq!(
            usage.sample(Reading::Available(42.0)),
            Reading::Available(42.0)
        );
        let unavailable = Reading::Unavailable("CPU time unavailable".into());
        assert_eq!(usage.sample(unavailable.clone()), unavailable);
    }
}
