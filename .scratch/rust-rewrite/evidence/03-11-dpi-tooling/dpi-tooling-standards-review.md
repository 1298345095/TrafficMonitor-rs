# Ticket 03/11 DPI tooling — Standards review

Base: `c17c803f1801dd3476d6becd46ad74757d751a68`.

Candidate: `bbad779ef3b4d80da8548f3c609b77e3a51fd03c` (single commit, `Prepare bounded manual DPI acceptance tools`).

Comparison: `git diff c17c803f1801dd3476d6becd46ad74757d751a68...bbad779ef3b4d80da8548f3c609b77e3a51fd03c`.

## Bounded-observation finding

**[P2] Keep details rendering off the core taskbar observer thread.** `scripts/smoke-taskbar.ps1:184–190` adds `PrintOwn` calling `PrintWindow` directly; `:379–385` invokes it before the taskbar recovery/geometry checks. [Microsoft documents PrintWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-printwindow) as synchronous/blocking and handled by the target application. A stalled details UI can therefore block indefinitely, preventing both the watch deadline and `finally` cleanup. Even a slow successful capture can hide taskbar clipping lasting over the preserved one-second limit (`:433,447,491`) by delaying the next geometry sample. This conflicts with the bounded paired-watch procedure in `docs/testing/manual-dpi.md:9,32–48` and the explicit requirement to retain that core deadline. Isolate capture in a separately bounded worker/process, or omit it while keeping geometry observation live; timeout must remain a failed/incomplete capture, and native capture storage must outlive any still-running native call.

## Other standards and heuristics

No additional actionable documented-standard or Fowler-baseline finding. Process identity is pinned by a process handle with image/start-time/hash evidence; each observation checks the original HWND and PID. Query-only PMv2 guards restore their caller before production creation/pumping. The private preflight is explicitly child-process scoped; the production fixture owns/destroys its details windows and retains independent preferences. Default taskbar behavior, reservation restoration and normal-exit checks remain present.

Reviewed immutable source, docs, repository/ADR 0005 and unsafe rules. Supplied test/lint results were not rerun. No builds, UI/input, native execution, SCM or scaling actions performed. Private preflight results do not certify an actual OS DPI transition.
