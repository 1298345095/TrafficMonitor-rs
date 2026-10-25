# 54: live projection during history backpressure

2026-10-25. Reviewed starting candidate: `5edc3605557503ede6c5991e1ae7dd50cca37cd7`. Timeliness fix: `f79e28fc359ba506c09f9ab3e913f9b5946a29d5`. Accepted tracing canonical `f06d18a6f40ab066702941912de208c412663402` merges cleanly as tested source `63b02c9404bd0f1f38c968172bffae55d402fac7`.

The [prior loss-fix evidence](54-process-refresh-review-fixes.md), original author evidence, review/closure reports and raw logs remain unchanged. The preceding manifest remains SHA256 `6185E96E2F7E3105767372D98E101813CFED234F63A5D6A520C1BA12E4326D05`; the original manifest remains `C38E4CA23D20738ECE682552F5E27650AA50DDC7D18582D25CD6A73E0B631A9A`. This note addresses the additional P2 in [Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket54-spec-closure.md); it does not reopen or rewrite the closed interval-loss fix or Standards closure.

## Narrow contract

The background Publisher still waits for accepted-history admission outside UI/view locks. The existing bounded standard channel first uses `try_send` only to detect a real Full result. It retains that exact command, publishes a paused live projection, then uses the original bounded blocking send. It never drops the observation or increases queue capacity.

The paused projection clears raw Available traffic, ranking rates and detail rates while preserving admitted counters and fences. Its reason identifies local history admission waiting and says service health has not yet been rechecked; it does not label the service crashed. Busy projection changes coalesce through the latest view instead of adding per-interval control/log events. No thread, heartbeat, queue or background framework was added.

Each batch retains the monotonic time of its nonblocking IPC read. Admission completion cannot replace that time with a fresh capture stamp. During recovery from history waiting, the existing capture timestamp also has to be recent. Old intervals still reach history, ranking retention and detail counters exactly once, but a delayed projection invalidates their live rates before publication. The real `sampled_at_unix_ms`, byte counts, elapsed interval and native heartbeat fields are unchanged. Only a recent Available interval restores live rates and resets healthy recovery progress.

The five-second progress threshold is unchanged. `progress_at` records service data observation, while a separate `resumed_observation_at` permits a normal five-second observation window after known local blocking. This is not a native freshness/heartbeat stamp and does not make old rates Available. It prevents an unobserved local-history wait from becoming evidence for an unwarranted pipe reconnect or SCM recovery action. On resuming the loop, existing SCM/pipe checks operate again; while blocked, the independently invalidated live projection remains unavailable.

The prior saturation regression now expects no raw live snapshot while interval 33 waits, rather than an Available snapshot 32. Its retained-total 6400, final 40-interval/8000-byte drain, UI responsiveness and shutdown assertions remain, with additional absent-rate/ranking checks. Sequence/source admission still advances only after successful history admission.

## Controlled red and green

All new raw evidence uses `E:/RIIR/TrafficMonitor-rs-notes/ticket54-admission-health-*.log`, separate from prior files. Builds reuse only `build-ticket34-target`, incremental=0/jobs=2.

- `red.log`: the new production-query gate exceeds the unchanged five-second window. On the reviewed code, it records `paused_tcp=true`, `drained_tcp=true`, retained 6400, accepted history 8000, fresh sequence 41 and final 8200. The assertion rejects old Available traffic during the indefinitely blocked local admission.
- `green.log`: after the fix, the same gate records both TCP-live flags false, a `history_admission_paused` reason, all 40 delayed intervals / 8000 bytes admitted exactly once, and fresh interval 41 restoring live data. The test also checks absent detail/ranking rates, unchanged capture timestamp, responsive public calls and no unexpected reconnect/restart action.
- The integrated controlled trace is `paused_tcp=false; paused_operation=history_admission_paused; paused_total=6400; drained_tcp=false; accepted_history=8000; fresh_sequence=41; final_bytes=8200; ui=7.7us; unexpected_health_action=false`. Interval 41 contributes 200 new bytes after the separately verified 8000-byte drain. The UI timing is an owned-fixture result, not collector performance evidence.
- Integrated result: **91 targeted cases passed / 0 failed / 0 ignored**. Library groups: controller 19, import worker 2, pipe refresh 4, refresh settings 3, native-heartbeat receipt 1, source coordinator 4. Integration harnesses: diagnostics 10, localization 9, connection pipe 1, details 3, history 7, process import 11, ranking 7, service pipe/security 10.
- Existing blocked-Manage exit drain, accepted-batch shutdown drain, duplicate/epoch/selection filtering, valid zero/failure and actual-duration rate cases remain passing. The diagnostics harness verifies the stable `Event`/`RunLog` integration after canonical tracing merge; this fix does not edit its backend or Cargo dependencies.
- `integration-fmt.log` and `integration-strict.log` pass formatting and `cargo clippy --all-targets -j 2 -- -D warnings`. Final source/log hashes are in the new `ticket54-admission-health-manifest.txt`. No author full-suite run occurred.

## Pending acceptance

Ticket 54's Status, Blocked by and all six unchecked AC remain unchanged. Independent original-axis closure and physical AC6 remain pending. These tests use controlled clocks/bytes, owned pipes/directories and injected worker/service-state boundaries; no live SCM/UAC/ETW/raw socket/network/TUN, native GUI, route, theme/DPI/mouse or current-input-desktop experiment was run. Actual publisher periods, native byte accounting and collector load remain unmeasured here.
