# Recovery 14 SCM-delay Standards review

Candidate `2114c6e5d4d49f9f3b57d6066f2780f16f01cabb`; comparison: `git diff f1c349cf6a19ca04bed1e2020d87ae757f72d20a...2114c6e5d4d49f9f3b57d6066f2780f16f01cabb`. Commits: merge `2114c6e` and fix `5cb1eea`.

## Documented-standard finding

**[P2] Do not defer every reported failed stop to SCM without ensuring recovery is queued.** The new `src/process_monitor/controller.rs:402–419` arm handles every `StoppedAfterFailure` by publishing `service_recovery_pending` and `continue`, with no restart path. Yet `src/service/runtime.rs:313–316` deliberately reports `SERVICE_STOPPED` with a nonzero exit code for ordinary `run()` errors, including pipe/log failures. `configure_recovery` at `src/service/installation.rs:642` sets only `SERVICE_CONFIG_FAILURE_ACTIONS`; it never enables non-crash failure actions.

With `fFailureActionsOnNonCrashFailures=FALSE`, SCM does not queue actions for a service that reports `SERVICE_STOPPED`, even when its error is nonzero. The new decoder classifies that status as `StoppedAfterFailure`; every desktop then waits indefinitely for an action that was never queued. Previous ordinary activation is now suppressed for this supported failure path. This conflicts with `docs/adr/0006-background-service.md`'s requirement “开机及故障恢复无需交互”. The new tests manually switch the query back to Running, so they do not establish that SCM will do so.

Ensure the failed paths deferred to SCM actually trigger its policy, or preserve bounded recovery for reported non-crash failures without bypassing crash recovery delays. Merely changing the flag during Update needs care: Microsoft's documentation says its change takes effect at the next system start. API evidence: [SERVICE_FAILURE_ACTIONS_FLAG](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actions_flag), [SERVICE_FAILURE_ACTIONSW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsw).

## Heuristics and scope

No additional actionable Fowler-baseline findings. Native status-buffer ownership and handle lifetimes are unchanged; clean/never-started decoding and Stop/Update recognition are internally consistent. No formatter/lint findings included.

Read-only immutable-source review against AGENTS/domain/ADR/Cargo standards and unsafe-checker requirements. No fixes, builds, SCM/native actions, or runtime acceptance performed. Earlier source-33 timing failure remains failed evidence; this candidate requires fresh live validation after correction.
