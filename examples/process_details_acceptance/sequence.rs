//! Bounded command and observation contract for the optional manual DPI fixture.

pub fn manual_seconds(arguments: &[String]) -> Result<Option<u64>, &'static str> {
    if arguments.is_empty() {
        return Ok(None);
    }
    if arguments[0] != "--manual-dpi" || arguments.len() > 2 {
        return Err("usage: process_details_acceptance EVIDENCE [--manual-dpi [30..240 seconds]]");
    }
    let seconds = arguments
        .get(1)
        .map_or(Ok(180), |value| value.parse::<u64>())
        .map_err(|_| "manual DPI deadline must be 30..240 seconds")?;
    if !(30..=240).contains(&seconds) {
        return Err("manual DPI deadline must be 30..240 seconds");
    }
    Ok(Some(seconds))
}

#[derive(Default)]
pub struct Transition {
    window: Option<u64>,
    invalid: Option<&'static str>,
    baseline_started: Option<u64>,
    baseline_complete: bool,
    target_started: Option<u64>,
    target_complete: bool,
}

impl Transition {
    pub fn observe(
        &mut self,
        elapsed_ms: u64,
        window: u64,
        dpi: u32,
        per_monitor_v2: bool,
        visible: bool,
    ) {
        if self.window.is_some_and(|prior| prior != window) {
            self.invalid = Some("details HWND changed during the transition");
        }
        self.window.get_or_insert(window);
        if !per_monitor_v2 {
            self.invalid = Some("details window is not per-monitor-v2 aware");
        }
        if !visible {
            self.invalid = Some("details window was hidden during the transition");
        }
        if !self.baseline_complete {
            if dpi == 120 {
                let started = *self.baseline_started.get_or_insert(elapsed_ms);
                self.baseline_complete = elapsed_ms.saturating_sub(started) >= 2_000;
            } else {
                self.baseline_started = None;
            }
        } else if !self.target_complete {
            if dpi == 144 {
                let started = *self.target_started.get_or_insert(elapsed_ms);
                self.target_complete = elapsed_ms.saturating_sub(started) >= 15_000;
            } else {
                self.target_started = None;
            }
        }
    }

    pub fn finish(&self) -> Result<(), &'static str> {
        if let Some(reason) = self.invalid {
            Err(reason)
        } else if !self.target_complete {
            Err("no stable actual 120-DPI baseline followed by 15 seconds at 144 DPI")
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_mode_is_opt_in_and_has_a_bounded_deadline() {
        assert_eq!(manual_seconds(&[]).unwrap(), None);
        assert_eq!(manual_seconds(&["--manual-dpi".into()]).unwrap(), Some(180));
        assert_eq!(
            manual_seconds(&["--manual-dpi".into(), "240".into()]).unwrap(),
            Some(240)
        );
        for value in ["0", "29", "241", "invalid"] {
            assert!(manual_seconds(&["--manual-dpi".into(), value.into()]).is_err());
        }
        assert!(manual_seconds(&["--other".into()]).is_err());
    }

    #[test]
    fn transition_requires_same_visible_aware_window_and_real_120_then_144() {
        let mut complete = Transition::default();
        complete.observe(0, 77, 120, true, true);
        complete.observe(2_000, 77, 120, true, true);
        complete.observe(3_000, 77, 144, true, true);
        complete.observe(18_000, 77, 144, true, true);
        assert!(complete.finish().is_ok());

        let mut replaced = Transition::default();
        replaced.observe(0, 77, 120, true, true);
        replaced.observe(2_000, 77, 120, true, true);
        replaced.observe(3_000, 88, 144, true, true);
        replaced.observe(18_000, 88, 144, true, true);
        assert!(replaced.finish().is_err());

        let mut unaware = Transition::default();
        unaware.observe(0, 77, 120, false, true);
        unaware.observe(2_000, 77, 120, true, true);
        unaware.observe(3_000, 77, 144, true, true);
        unaware.observe(18_000, 77, 144, true, true);
        assert!(unaware.finish().is_err());

        let mut synthetic_only = Transition::default();
        synthetic_only.observe(0, 77, 96, true, true);
        synthetic_only.observe(2_000, 77, 96, true, true);
        synthetic_only.observe(3_000, 77, 144, true, true);
        synthetic_only.observe(18_000, 77, 144, true, true);
        assert!(synthetic_only.finish().is_err());
    }
}
