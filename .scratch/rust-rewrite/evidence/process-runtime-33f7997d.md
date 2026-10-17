# Frozen process-frontier runtime batch — 2026-10-17

**Partial results; not an overall acceptance pass.** The coordinator completed
the six-consent batch and removed the service. Tickets 10 / 14 remain
in-progress; no acceptance boxes are changed by this record. Later code changes
do not retroactively validate the frozen package.

Package source: `33f7997d17b5494f4b2f3a2678eab547ccd300ba`, tree
`539e96bc54ab18cb7e8dece1d7e0542d0f90ce0c`, Build ID
`0.1.0-33f7997d17b5-1792239745439`; installed service SHA-256
`97C4E4CDD7C91DF01A5AD38100A93A1C6D80AD604EB22DFB45DB724565973B8B`.
See [static identity](process-validation-static.md). The final external
[runtime summary](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-verification.md)
has SHA-256 `C694AC23BD06222D54F6B6F8AD22E40568D8D420796283ABEB24D84D49D70157`.
This tracked summary was prepared read-only from retained evidence; it performs
no runtime, build or source action. Raw evidence stays at the absolute external
links below; personal snapshots and unrelated screenshots are not copied.

## Actual results

| Check | Result and raw evidence |
| --- | --- |
| Upgrade policy migration | **PASS.** Old 2/2/2-second policy, denied Update preserving PID/hash/policy, approved Update to exact candidate and 2/10/60 policy were observed. Configuration migration does not prove later restart timing. [Baseline](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/baseline-running.json), [denied Update](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/update-cancel.json), [candidate](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/updated-service.json). |
| Idle consumer heartbeat | **PASS on extended observation.** The first observer had only 19.218 seconds of Available views; the extended observer has 31 views over 30.966 seconds, sequences 3–33 and maximum heartbeat age 2061 ms. [Initial](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/heartbeat-initial-summary.json), [extended](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/heartbeat-extended-summary.json), [raw](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/heartbeat-extended.jsonl). |
| TCP/IPv4 | **Strict PASS**, one run. [Report](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/tcp4.json). |
| UDP/IPv4 | **FAILED / unverified**, one run: Interrupted by network attribution at sequence 14. Counter 18 describes rejected aggregated flow rows, not proven packets; discarded row identities/topology are absent. [Report](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/udp4.json), [independent triage](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/udp4-independent-triage.md). |
| TCP/IPv6 | **FAILED / unverified**, one run: Interrupted by attribution at sequence 13, 15 unattributed aggregate entries, zero ETW event/buffer loss. [Report](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/tcp6.json), [failure detail](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/tcp6-failure-summary.json). |
| UDP/IPv6 | **Strict PASS**, one run. [Report](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/udp6.json). |
| Scoped stall / watchdog | **Scoped PASS.** Pinned PID 49016 exited at helper elapsed 40.647 s; PID 38044 was Running at 42.744 s, with a distinct session/TID and received heartbeat. Correlated logs retain capture_stalled and service_loop_stalled. UI probes: 53, maximum 79 ms, 26 unavailable observations and changing memory values. This does not resolve the later exit fault. [Fault](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/fault-stall.json), [watchdog](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/machine-logs/service_watchdog-1792240427248-49016-1.log), [heartbeat](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/stall-recovered-heartbeat.json), [UI](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/stall-gui-summary.json). |
| ExitProcess restart delay | **FAILED.** Fresh PID 38044 was faulted at elapsed 64 ms; PID 28496 was already Running at 335 ms, not a demonstrated 10-second SCM restart. The candidate desktop log also records an automatic-start attempt returning Ok. Helper stage=completed establishes only its narrower exit/new-PID observations. [Fault](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/fault-exit.json), [desktop log](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/desktop-logs/desktop-1792240382813-22956-0.log). Source correction is a separate pending follow-up, not validated here. |

All four captures have asymmetric 65,536/32,768-byte endpoint totals and explicit
release/disconnect returning zero requests/Idle; those facts do not override the
failed complete-window verdicts. No predicate was weakened or protocol retried
to seek green. The paused batch and independent continuation are retained in
the [matrix](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/matrix-summary.jsonl)
and [staged continuation](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/staged-continuation.md).

The [logger watch](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/exit-logger-watch.jsonl)
correlates old/new owner sessions and GUIDs, but has zero direct dead-owner/SCM-zero
or old-owner/new-SCM observations. Non-atomic observations do not prove the
reclamation operation. **Direct orphan-reclamation evidence remains a gap.**

Actual positive [taskbar pixels](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/gui-positive-taskbar.png)
show upload/download 43.1 KiB/s for controlled helper identities. Both Top 5
captures were obscured and are invalid positive-rendering evidence; only their
[qualifications](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/gui-capture-qualification.json)
and [second qualification](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/gui-ranking-visible2-qualification.json)
are linked here. Live positive Top 5 remains unverified. Non-fixture names during
Specific-loopback do not establish physical-interface leakage: the
[read-only diagnosis](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/gui-selection-readonly-diagnosis.md)
leaves that hypothesis **UNPROVEN**, with no retained endpoint/LUID/topology proof
or source selection bypass established. It does not establish every row's origin.
Frozen TCP-only panel wording is a known stale-copy limitation, not protocol evidence.

## Exit, cleanup and preservation

The collecting candidate exited normally; [history hashes](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/normal-exit-history.json)
were unchanged across three seconds, while the service log separately records
zero requests/Idle. Maintenance reopen briefly resumed the saved choice; the
supported Release control saved disabled and returned Idle before Uninstall.
[Restored choices](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/native-choices-restored.json)
record the original four display items, Automatic selection and collection disabled.

[Cleanup](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/cleanup.json)
and [SCM output](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/scm-after-uninstall.log)
record 1060, no installed EXE/directory, retained diagnostics, four unchanged
original configuration/history file hashes and unchanged initially absent Run
value. All three ordinary desktop sessions recorded elevated=false and normal
exit code 0. [Product/helper inventory](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/remaining-products.json)
and [owned-script inventory](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/remaining-owned-scripts.json)
are empty; [final process check](E:/RIIR/TrafficMonitor-rs-notes/process-runtime-33f7997d/final-process-check.json)
at `2026-10-17T13:04:37.5140898Z` records both counts zero and service absent.
Process cleanup is not inferred from SCM 1060 alone.

The external final summary records a read-only native-history comparison at
`2026-10-17T13:03:42Z`: both baseline dates and their existing daily contributions
remain, prior-day totals are exact, and the active day grew during ordinary
monitoring. Version/unit/date semantics and null legacy_import are unchanged.
This is daily-total preservation, not byte-identical active history or per-packet
accounting. Personal raw history remains external.

The batch supersedes earlier waiting-for-runtime statements only for the
observations above. TUN, actual system DPI transitions, Run registration, real
login/logout, seven-day stability and other unperformed scenarios remain pending.
Tickets 10 / 14 / 15 / 22 are not resolved by this batch; total remains **21 / 48**.

Subsequent source follow-up: ticket 14's independently reviewed correction is
merged at `6fea8748c97538d8f6d3dd9dc158b9d261e48863`; see
[source closure and merge evidence](14-runtime-failure-closure.md). This
supersedes the earlier pending-source-follow-up status only. No new frozen
artifact or live delay/orphan reacceptance is recorded; all source-33 runtime
verdicts above remain unchanged.
