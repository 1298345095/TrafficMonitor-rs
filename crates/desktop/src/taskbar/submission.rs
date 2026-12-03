//! Completion boundary shared by native submissions and deterministic retry tests.
use std::cell::Cell;

pub(super) fn submit_if_needed(
    pending: &Cell<bool>,
    surface_valid: impl FnOnce() -> bool,
    submit: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if !pending.get() && surface_valid() {
        return Ok(());
    }
    // Retain failed submissions even when the surface remains valid. A successful
    // submission acknowledges all text, rendering and input-order work together.
    pending.set(true);
    submit()?;
    pending.set(false);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_submission_retries_the_same_frame_with_a_valid_surface() {
        let pending = Cell::new(true);
        let attempts = Cell::new(0);
        let result = submit_if_needed(
            &pending,
            || true,
            || {
                attempts.set(attempts.get() + 1);
                Err("native submission failed".into())
            },
        );
        assert_eq!(result, Err("native submission failed".into()));
        assert!(pending.get());

        // No new content marks the frame dirty between failure and this retry.
        submit_if_needed(
            &pending,
            || true,
            || {
                attempts.set(attempts.get() + 1);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(attempts.get(), 2);
        assert!(!pending.get());
        submit_if_needed(
            &pending,
            || true,
            || panic!("equal committed frame resubmitted"),
        )
        .unwrap();
    }

    #[test]
    fn invalid_surface_requires_submission_and_failure_remains_pending() {
        let pending = Cell::new(false);
        let result = submit_if_needed(
            &pending,
            || false,
            || Err("surface recovery failed".into()),
        );
        assert_eq!(result, Err("surface recovery failed".into()));
        assert!(pending.get());

        let submitted = Cell::new(false);
        submit_if_needed(
            &pending,
            || true,
            || {
                submitted.set(true);
                Ok(())
            },
        )
        .unwrap();
        assert!(submitted.get());
        assert!(!pending.get());
    }
}
