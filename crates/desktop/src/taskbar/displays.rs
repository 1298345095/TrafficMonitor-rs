//! Own one independently recoverable presentation per selected taskbar.
use super::{DisplayContent, HWND, ReconcileOutcome, TaskbarDisplay, TaskbarTargets};
use crate::taskbar_target::TaskbarTargetPreference;

#[derive(Default)]
pub struct TaskbarDisplays {
    views: Vec<TaskbarDisplay>,
}
impl TaskbarDisplays {
    pub fn iter(&self) -> impl Iterator<Item = &TaskbarDisplay> {
        self.views.iter()
    }
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// Retain failed undo records and continue releasing other displays.
    /// # Errors
    /// Failed restorations remain available for retry.
    pub fn release_all(&mut self) -> Result<(), String> {
        self.retain_roots(&[])
    }

    fn retain_roots(&mut self, roots: &[HWND]) -> Result<(), String> {
        let mut failures = Vec::new();
        let mut index = 0;
        while index < self.views.len() {
            if roots.contains(&self.views[index].root) {
                index += 1;
                continue;
            }
            match self.views[index].try_detach() {
                Ok(_) => {
                    self.views.remove(index);
                }
                Err(error) => {
                    failures.push(error);
                    index += 1;
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }

    /// # Errors
    /// Reports failed displays without withdrawing successful selections.
    pub fn reconcile(
        &mut self,
        controller: HWND,
        content: &DisplayContent,
        inventory: &TaskbarTargets,
        preference: &TaskbarTargetPreference,
    ) -> Result<ReconcileOutcome, String> {
        preference.validate()?;
        let roots = inventory.selected_roots(preference, &self.views);
        let previous = self.views.len();
        let mut failures = Vec::new();
        if let Err(error) = self.retain_roots(&roots) {
            failures.push(error);
        }
        let mut outcome = if self.views.len() == previous {
            ReconcileOutcome::Unchanged
        } else {
            ReconcileOutcome::LayoutChanged
        };
        for root in roots {
            if let Some(view) = self.views.iter_mut().find(|view| view.root == root) {
                // Update retains the new content even when Explorer's old child has gone.
                let _ = view.update(content.clone());
                let result = view.reconcile_to(root);
                match result {
                    Ok(ReconcileOutcome::Recovered) => outcome = ReconcileOutcome::Recovered,
                    Ok(ReconcileOutcome::LayoutChanged)
                        if outcome == ReconcileOutcome::Unchanged =>
                    {
                        outcome = ReconcileOutcome::LayoutChanged;
                    }
                    Ok(_) => {}
                    Err(error) => failures.push(format!("{root:?}: {error}")),
                }
            } else {
                match TaskbarDisplay::attach_to(controller, content.clone(), root) {
                    Ok(view) => {
                        self.views.push(view);
                        outcome = ReconcileOutcome::Recovered;
                    }
                    Err(error) => failures.push(format!("{root:?}: {error}")),
                }
            }
        }
        if failures.is_empty() {
            Ok(outcome)
        } else {
            Err(failures.join("; "))
        }
    }
}
