# 14 SCM recovery delay diagnosis

Source observation: frozen `33f7997d`, installed service SHA-256 `97C4E4CDD7C91DF01A5AD38100A93A1C6D80AD604EB22DFB45DB724565973B8B`. Root ran the coordinated six-consent batch and owns live acceptance evidence/cleanup. This author only read the copied files and ran isolated tests; no additional service, ETW, desktop, UAC or fault actions were taken.

## Original feedback and minimal red

`E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/fault-exit.json` starts at UTC `2026-10-17T12:53:11.8231304Z`. Its monotonic elapsed observations are injection at 64 ms, old PID 38044 still running at 68 ms, and replacement PID 28496 running at 335 ms. Thus replacement was observed 271 ms after injection, violating the already queried 2/10/60-second SCM delay policy.

Copied desktop log `desktop-1792240382813-22956-0.log`, line 115, records `timestamp_unix_ms=1792241592271`, `operation=service_exited` and automatic Start `Ok(())`; line 117 observes replacement at `1792241592520`. New service run `service-1792241592081-28496-0.log` starts at `1792241592081`. A successful ordinary desktop Start occurred during this interval. These logs do not expose the internal queued SCM action or prove which mechanism created the process solely from PID timing.

The author advanced the isolated worktree to exact integration `46cef420588016385fe995ee4e3376e6b9e32443`; the relevant controller matches observed 33 source. Command `cargo test --lib unexpected_service_exit_leaves_restart_to_scm_with_two_active_clients` drove the actual worker with two private real Windows pipe leases and Running → Stopped query results. It failed in 0.62 seconds: [two automatic Start calls, expected zero](14-recovery/ticket14-scm-delay-red.log). Reducing to one client still failed with [one automatic Start, expected zero](14-recovery/ticket14-scm-delay-single-red.log). This original seam used the collapsed Stopped state returned by the old native decoder, which discarded the native stop error; final regressions distinguish it explicitly.

Before changing production behavior, these ranked, falsifiable hypotheses were sent to the coordinator, who reported them to the user:

1. The controller's ordinary Start bypasses SCM after a failed stop. Preserving native failed-stop status and suppressing automatic Start for that status should make both seam failures disappear while preserving clean initial activation.
2. Multiple independent clients are necessary to trigger the race. Reducing to one client should remove the failure. The single-client red falsified necessity; two clients amplify the attempts.
3. SCM or service code restarts independently before the configured delay. With all ordinary client Start calls eliminated, a future live run would still restart early. This hypothesis is not proven or excluded by isolated tests and remains part of coordinated reacceptance.

## Ownership boundary and correction

`QueryServiceStatusEx` already supplies `dwWin32ExitCode` / `dwServiceSpecificExitCode`. The decoder now preserves failed stopped status instead of collapsing every native stopped status. Ordinary automatic activation is limited to clean stopped (0) or never-started (1077); failure stopped (including 1067 or service-specific 1066) is displayed unavailable with its raw codes and left to SCM. No local delay copies the SCM schedule, and no per-client ever-running latch or persistent recovery owner is introduced. A new client during the failure delay therefore obeys the same global status. Stop/update still recognize both stopped forms, and explicit user Start retains its existing path.

Regressions cover one and two active clients, a new client first observing failed stopped status, reconnection once the SCM query becomes Running without any client Start, and disabled collection observing Running followed by clean Stopped then explicit enable. Native status fixtures cover codes 0, 1077, 1067 and 1066 with service-specific error 42. These are decoder/worker tests using a private real pipe and query/recover closures, not real SCM proof.

The API boundary follows Microsoft's [SERVICE_STATUS_PROCESS](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_status_process) exit-code contract, [system error 1077](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299-) and [SERVICE_FAILURE_ACTIONSW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsw) failure ownership. Context7 was queried first; direct official documentation supplied the precise status semantics.

Live reacceptance remains pending after the source fix. Neither these tests nor the earlier package's binaries satisfy actual restart timing acceptance. The 33 batch timing failure remains a failure; ticket 14 stays in progress.

## Frozen fix checks

Source fix `5cb1eea853ae86f750f757611b8dd150916c04e9` is based on integration `46cef420588016385fe995ee4e3376e6b9e32443`. Final source `2114c6e5d4d49f9f3b57d6066f2780f16f01cabb` also merges exact integration `f1c349cf6a19ca04bed1e2020d87ae757f72d20a` (ticket 25); no service/controller conflict required resolution. On that final source, [all 22 library tests](14-recovery/ticket14-scm-boundary-final-tests.log), [strict all-target Clippy](14-recovery/ticket14-scm-boundary-final-clippy.log) and [format check](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/14-recovery/ticket14-scm-boundary-final-fmt.log) pass. No real SCM/ETW/GUI operation was invoked by this diagnosis or those checks. No temporary debug instrumentation remains.
