# Ticket 44 Standards review

Candidate: `17a2dbe7e41cb4bebc4fb13806b14e9e7f3a6676`.

Comparison: `git diff f1c349cf6a19ca04bed1e2020d87ae757f72d20a...17a2dbe7e41cb4bebc4fb13806b14e9e7f3a6676`.

Commits: `17a2dbe`, `97aa095`, `f284a9f`, `8aa6960`.

## Documented-standard finding

**[P3] Keep replacement fonts owned across partial control-layout failure.** `src/process_ranking_window.rs:442–461` and `src/process_ranking_window/options.rs:202–221` perform the same sequence: `GetDlgItem(...)?; SetWindowPos(...)?; SendMessageW(..., WM_SETFONT, font...)` for each control, followed only afterward by `self.font.replace(font)`.

If a later lookup or placement fails, `?` drops the local replacement Font. Its destructor deletes the HFONT, while earlier successfully processed live controls still retain that handle from WM_SETFONT. The owner's previous font remains stored, so neither font ownership nor control state matches the destructor's “no longer … used by a live control” SAFETY claim. This violates `docs/adr/0005-native-win32-ui.md`'s explicit resource-lifecycle responsibility (“资源生命周期管理”). Complete fallible lookups/placements before handing the replacement font to any controls, or roll back/retain the replacement until every control is safe. Apply the correction at both sites.

## Fowler baseline

No additional actionable heuristic findings. The two affected loops share the same lifetime mistake; they are reported as one defect rather than duplicating a separate smell finding. Existing DisplayContent positional-vector feedback is not repeated.

Otherwise, scoped PMv2 restoration, boxed callback-state lifetime, transparent-child identity checks/destruction, tooltip ownership, and read-only own-process pointer/menu/tooltip observations are consistent with the documented boundaries. Retained import promotion uses authorized snapshots and restores native bytes on receipt failure, preserving ADR 0002's independent-data boundary.

Review was immutable-source/read-only; supplied tests/Clippy/fmt were not rerun. No builds, UI/input, SCM, or other native actions were performed. The old candidate's mouse harness has since been superseded by a separately coordinated script-only correction, per root; that harness issue is not counted as a production Standards finding. Actual current-desktop execution/acceptance is owned by root and is not certified here. Recovery-14 reports are unchanged.
