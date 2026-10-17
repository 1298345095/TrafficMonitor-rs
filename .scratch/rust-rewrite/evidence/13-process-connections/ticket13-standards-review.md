# Ticket 13 — Standards/FFI review

Base: `4105979d9883d3e9eec9df0febaee87ed517cefc`.

Candidate: `c2f1c74e5459522705f48fd810e085a2d6edbbfb` (single commit, `Add asynchronous lifetime-safe process connection details`).

Comparison: `git diff 4105979d9883d3e9eec9df0febaee87ed517cefc...c2f1c74e5459522705f48fd810e085a2d6edbbfb`.

## Documented-standard finding

**[P3, safety documentation] Explain the two test-side native handle lookups locally.** `tests/process_connections_window.rs:28,55` introduce bare `unsafe { GetDlgItem(Some(hwnd), …).unwrap() }` blocks in the notification constructors. The [unsafe-checker skill, Required Documentation](C:/Users/ctrls/.agents/skills/unsafe-checker/SKILL.md) requires `// SAFETY: <why this is safe>` at unsafe blocks. Add the live same-thread production-window/control ownership justification at those lookups. Comments at lines41/62 describe the separate later SendMessage blocks. This is a documentation gap, not an identified invalid handle use; enabled all/pedantic lints do not enforce the restriction lint for undocumented unsafe blocks.

## Other standards and heuristics

No additional actionable documented-standard or Fowler-baseline finding. Four native tables use capped, initialized aligned storage, checked returned lengths/count arithmetic and unaligned row copies; no native references escape. RAII process handles retain verified PID/birth identity across table reads, and post-query liveness/birth checks prevent assigning a replacement lifetime's rows. The worker keeps owned targets/results, performs native calls off the service/UI thread, and suppresses publication after retirement. Per-session replacement starts with separate state.

Whole-message budgeting reserves actual serialized traffic/diagnostic bytes before trimming connection payloads; row loss marks incomplete data without altering traffic. Client validation and model session/freshness checks retain unavailability semantics. Native controls keep callback state, output storage and fonts live through their synchronous uses; HWND destruction precedes boxed state/font release. This follows ADR 0005/0007's native-resource and two-process responsibilities.

Read immutable source/tests and repository/domain/ADR/Cargo rules. Supplied targeted results were not rerun; final suite was pending at assignment. No builds, product/native/UI/service/CPU actions performed. Tests do not replace later actual usability acceptance.
