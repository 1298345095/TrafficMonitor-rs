# Ticket 11 DPI — Standards review

Base: `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`.

Candidate: `da489c8f1d6ec297dbc59cdcef7f8a684231eb3d` (single commit, `Create process details in a scoped per-monitor DPI context`).

Comparison: `git diff a8444cdd3652a50cad2b1ab5983b727bc5f5b7de...da489c8f1d6ec297dbc59cdcef7f8a684231eb3d`.

**PASS — zero actionable documented-standard violations or Fowler-baseline findings.**

`src/process_details_window.rs` scopes the thread DPI change with a private RAII guard. A failed entry is not treated as an owned context; successful entry retains the previous context and restores it on ordinary returns and propagated construction errors. Nested refresh/layout/font scopes restore their immediate caller's context. The guard stays local to the UI-thread call and adds no global DPI policy or setting.

The top-level HWND and its children are created under PMv2. Saved outer DIPs are scaled once using the newly created HWND's DPI, rather than the unaware owner's DPI. The fallible post-creation `SetWindowPos` occurs after the existing owning window wrapper is established, so an error destroys the HWND before boxed callback state is freed. The added scope does not change child/font ownership: synchronous font publication finishes before the old font is deleted, and the final font remains alive until child destruction. Native calls have local SAFETY explanations consistent with ADR 0005's explicit DPI/resource-lifecycle responsibility.

`tests/process_details_dpi.rs` checks real production HWND/child awareness, caller restoration, physical geometry, font metadata and DIP persistence from an unaware caller on an isolated desktop in a child process. Its scope does not claim an actual monitor transition or alter OS scaling.

Reviewed the fixed source, native test, repository/domain/ADR rules, Cargo lints and unsafe guidance. Supplied focused-test/Clippy/fmt results were not rerun. No builds, UI/input, SCM, or OS-scaling actions performed; actual desktop acceptance remains separate.
