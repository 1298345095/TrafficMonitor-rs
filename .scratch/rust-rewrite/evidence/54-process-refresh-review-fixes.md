# 54: independent review fixes and canonical integration

2026-10-25. Original reviewed candidate: `3c053d043efa65a73e209197b2b9a743e6f47f66` / implementation `aae850b292c4e57d189ac908ca348d898341988d`. Fix commit: `b3d6d837f1bcb016df93069fa07a5ef5a94ac720`. Canonical `ab9f30bedcfa3e2db7b9b0279f6b3dede49d12ef` is merged in tested source `5ab4e93168517817cfdfe4404b66cd569ec1750d`.

The original [author evidence](54-process-refresh-author-offline.md), [Spec report](E:/RIIR/TrafficMonitor-rs-notes/ticket54-spec-review.md), [Standards report](E:/RIIR/TrafficMonitor-rs-notes/ticket54-standards-review.md), original logs and `ticket54-process-refresh-manifest.txt` remain unchanged. Original manifest SHA256 remains `C38E4CA23D20738ECE682552F5E27650AA50DDC7D18582D25CD6A73E0B631A9A`. This note corrects the earlier assumption that reporting history queue loss could satisfy completed-interval admission. It does not rewrite that earlier evidence or claim independent closure.

## Spec P2: history admission precedes publication

The real production call chain is `ProcessMonitorController::spawn_with_history_handle` -> spawned process-monitor worker -> `worker_with_service` -> `Publisher::send_admitted`. UI handle calls do not execute Publisher. A blocking send while holding the shared history commands mutex would nevertheless block UI query/import/shutdown, so that approach was rejected.

The bounded 32-command standard channel remains unchanged. Before each nonblocking IPC read, the background worker obtains a short-lived `ProcessHistoryAdmission` token by cloning the existing sender under a short mutex guard. It then releases the mutex before reading or waiting. Each complete Available interval is sent through this token with bounded background backpressure before ranking, details, latest view, source retirement or sequence/healthy-selection progress advance. There is no observation `try_send` drop and no queue-size increase. A closed history worker reports a real admission error without advancing the interval fence.

The token belongs to the current read/batch only. UI shutdown promptly closes new/control admission and queues Quit, while a batch already accepted from IPC retains ownership long enough to deliver every included interval. The stopped flag no longer skips the remaining accepted intervals. Dropping the batch token lets the history receiver drain to its final save. No permanent sender is held across a later unrelated Manage callback, preserving ticket 19's independent exit drain.

UI queries/imports still use nonblocking control admission and report a full/closed control queue. They do not hold a mutex across history I/O or queue waits. Service-side bounded-mailbox eviction remains a separate explicit pre-delivery gap; it is not used to excuse loss after desktop IPC acceptance.

The former owned-buffer test expected eight discarded history observations. That assertion described the defect and was replaced by a production-thread/real-pipe regression. Its original source remains available in the immutable reviewed commit.

## Standards P3: one connection-table budget helper

`limit_connections` now accepts the caller's explicit envelope reserve and returns serialization errors. Ordinary snapshot/diagnostic replies reserve 32 bytes and propagate serialization failure, preserving their existing policy. Batch projection reserves that amount plus the existing 256-byte batch envelope and preserves its prior best-effort table omission policy. Both use the same actual escaped traffic-byte calculation, connection-table cap/truncation and final serialized-size check. No serialization framework or new dependency was introduced.

The existing maximum-payload private-pipe test now exercises both ordinary diagnostic and batch delivery, with 512 maximal names and 256 flows, bounded/truncated connection tables, <=1 MiB replies and empty/unavailable delivery after release.

## Red, green and integration evidence

New raw files are separate from the original evidence, under `E:/RIIR/TrafficMonitor-rs-notes/ticket54-review-fix-*.log`. All builds use the exclusively assigned `build-ticket34-target`, incremental=0 and jobs=2. No author full-suite run was performed.

- `red.log`: the new regression blocks the existing history Query/save branch on its owned worker. The reviewed implementation fails with `history admission lost 8 intervals; saved totals are partial` after a full queue and a further IPC batch.
- `green.log`: the same behavior passes after token/backpressure admission. The regression publishes 32 controlled 100 ms intervals while history is blocked, then pauses its private pipe so eight more completed intervals arrive as one batch. Latest sequence/details remain at 32/6400 while the next history admission waits. UI snapshot/query/shutdown remain responsive. Releasing the query and exiting saves all 40 accepted intervals / 8000 bytes exactly once.
- `integration-controller.log` records the measured controlled trace: `stalled_sequence=Some(32); stalled_total=6400; drained_total=8000; ui_elapsed=Ok(14.8us); finish=Ok(()); history_error=None`. The asserted UI bound is 250 ms; this measurement is a fixture result, not a native collector load claim. All 18 controller cases pass, including blocked-Manage exit drain, selection fences, reconnect, source epochs and no duplicate history.
- The two existing owned import-worker cases pass using the admission contract, including accepted history draining independently of blocked import preview I/O.
- Canonical integration resolved only two manual conflicts: union of distinct translation entries, and the import report preserving both 55 shared-theme wording and 54 actual-data/pending-service wording. The new pure settings regression imports shared theme and an exact 750 ms data period together, then proves their independent native preferences survive reimport without modifying the source.
- Integrated targeted result: **80 passed / 0 failed / 0 ignored**. Controlled library groups: controller 18, import worker 2, pipe refresh 4, refresh settings 3, private-heartbeat receipt 1, source coordinator 4. Integration harnesses: process import 11, localization 9, connection pipe 1, details model 3, history 7, ranking 7, service pipe/security 10.
- `integration-check.log`, `integration-fmt.log` and `integration-strict.log` confirm all-target compilation, formatting and `cargo clippy --all-targets -j 2 -- -D warnings`. Final source/log hashes are in the separate `ticket54-review-fix-manifest.txt`.

The implementation continues using existing std/serde/windows primitives. Standard bounded channels supply queueing/backpressure; the token lifetime, accepted-batch ownership, lease and epoch policies remain thin project-specific code. `RunLog`/`Event`, diagnostics and Cargo are unchanged by these review fixes; ticket 56 owns the logging backend migration.

## Acceptance boundaries

Ticket 54's Status, Blocked by and all six unchecked AC remain unchanged. Physical publication periods, ETW/traditional byte accounting and collector load, native input-desktop UI and independent review closure remain pending. Only controlled samplers, owned Windows pipes, owned user-data directories and injected worker/service-state boundaries ran here. No live SCM/UAC/ETW/raw socket/network/TUN, native GUI, route, theme/DPI/mouse or current-input-desktop experiment was executed for these fixes.
