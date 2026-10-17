# Taskbar observer startup — Standards/FFI review

Base: `5b92d58669c74d7f52cf71a6576c4073d0a8cb61`.

Reviewed candidate: `a9c5bd4d9857dd7883b40195092c11cfdf8f280b` (single commit, `Wait for owned desktop diagnostics within startup budget`).

Comparison: `git diff 5b92d58669c74d7f52cf71a6576c4073d0a8cb61...a9c5bd4d9857dd7883b40195092c11cfdf8f280b`.

**PASS — zero actionable documented-standard/FFI violations or Fowler-baseline findings.**

`scripts/smoke-taskbar.ps1` replaces the fixed 300 ms assumption with an actual readiness predicate under the existing ten-second startup deadline. Only an absent child is retried. Before reading, the controller and direct child 1002 must match the original process; the child must have the expected parent and STATIC class. The native read budget is `min(2000, remaining_ms)`, not a fresh two-second extension. Process exit, wrong identity, read failure/timeout and expiration remain hard failures. Ownership/direct-child identity is rechecked after a successful read, and taskbar view discovery follows readiness. The existing independent-DataRoot validation is retained.

The synchronous WM_GETTEXT binding uses live output storage and records the failing HWND, timeout and native error. Startup trace/sidecar records preserve actual phase and handles even before the main report exists. No new native resource owner, retained pointer or DPI-context change is added to the observer; its existing cleanup remains intact, consistent with ADR 0005's explicit native-resource responsibility.

`tests/taskbar-startup.ps1` loads the actual candidate native declarations and readiness function. Private desktop workers retain their callback delegate, destroy the parent/children before class teardown, join before closing the desktop, and bound the external test child. Delayed readiness, wrong-owner rejection and valid-target timeout exercise different real boundaries without weakening read failures. The test seam is specific to this readiness function, not a generic framework.

Evidence clearly separates the unrecorded live child identity from the demonstrated private readiness failure and preserves the interrupted fixture's nonzero exit. No actual DPI transition or product fix is claimed. Supplied private results were inspected, not rerun. No builds, product launches, native/UI/input, SCM or scaling actions performed; no production/EXE changes reviewed.
