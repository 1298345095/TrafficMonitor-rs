# 14 runtime fatal-stop recovery boundary

The [original independent Standards report](14-recovery/recovery14-scm-delay-standards-original.md) is preserved verbatim, including its P2 finding against frozen `2114c6e`. Its source remains `E:/RIIR/TrafficMonitor-rs-notes/recovery14-scm-delay-standards-review.md`; no review result was overwritten. Root's separate Spec review had zero findings. This note records the author's correction and evidence; independent narrow re-review is still required.

## Finding and boundary

The controller correctly stopped issuing ordinary Start after failed stopped status, but the runtime could still report `SERVICE_STOPPED` with a nonzero error when its loop returned `Err`. With the default non-crash failure flag false, that reported stop does not queue recovery. Clients could therefore wait indefinitely. Changing this flag during Update is insufficient for the current boot: Microsoft's [SERVICE_FAILURE_ACTIONS_FLAG](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actions_flag) documents both the false/true distinction and the next-system-start activation boundary. Context7 returned no exact flag documentation; direct Microsoft documentation supplied the decision-critical facts.

The runtime completion branch now attempts the existing flushed `service/run failed` diagnostic, then aborts its own service process without reporting `SERVICE_STOPPED`. The installed [failure actions](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsw) therefore cover this failure form without a new flag, reboot, installation change or client delay timer. Normal completion still reports stopped with code 0. If diagnostics are unavailable, fatal exit still occurs; there is no guarantee that an unavailable log can record the cause or that abort creates a dump.

## Red / green at the production finish seam

The old completion branch was first extracted without changing its behavior into private `runtime::finish`, called by the real `run` path. Only native status reporting and fatal process termination are injectable in unit tests; no production fault command was added. Command `cargo test --lib service::runtime::tests` ran two tests: the normal-stop case passed and the failed-runtime case [failed](14-recovery/ticket14-runtime-finish-red.log) because the old branch reported stopped with error 109 instead of taking fatal exit.

After the correction, three focused tests pass: a real service `RunLog` contains the raw failure code and remains marked unfinished before the fatal callback; successful completion after real `normal_exit` reports stopped 0 and retains its normal marker; unavailable diagnostics still take fatal exit without reporting stopped. This tests the actual production completion decision and file flush ordering, rather than mirroring the controller's status enum. Native callbacks are replaced at the boundary: the tests neither abort the test process nor register a service, and do not prove native SCM timing.

The existing clean0/never-started1077 activation and failed-stop client behavior remain unchanged. All actual 14 restart timing and orphan acceptance gaps remain pending coordinated validation. No additional SCM, ETW, desktop, UAC, reboot or live fault operation was performed for this correction.
