# Narrow retention-fix review

Source correction: `12cf8d307d22cf9894ce80a2361cfe8b347efbac`; reviewed final branch commit: `af63bd0816c286210546d06dfe14693c00b8d7b9`. The three changed production files are unchanged between those commits.

**Status: original finding 2 is resolved by source and targeted regression evidence. No new blocking defect established in this delta.** The original two-P2 review remains unchanged as the historical review of `439af8a`.

Ticket 11:22 requires “有过流量的进程保留可回看的条目…聚合不重复加总.” `src/process_monitor/controller.rs:170-194` now updates the worker-owned retained accumulator before replacing the latest view. Thus an accepted interval containing short-lived A survives a later empty transport snapshot even when the UI reads neither until afterward. `src/desktop.rs:272-275` takes a cheap retained-model clone instead of using the UI timer to accumulate raw intervals. No raw-snapshot backlog or persistent-history feature was introduced.

The `RefCell` accumulator remains confined to the controller worker. Its update happens before the view mutex is acquired; display reads clone immutable published state. `src/process_details.rs:115-122` uses copy-on-write state, so later accumulation does not mutate a view held by a reader. Request/unavailable publications invalidate rates while preserving confirmed totals, and the existing accepted-sequence/retired-session fence remains upstream of accumulation. Window visibility and handle drops do not become collection owners; terminal shutdown remains unchanged.

The new production-controller/private-real-pipe regression directly covers the original counterexample: Available N contains confirmed A, Available N+1 is empty, and the first resumed display read retains exactly 4,096 bytes and an idle zero rate. It additionally checks distinct reused-PID lifetimes, removal of unconfirmed observations, unavailable rates without total loss, refresh without reaccumulation, immutable held state, and rejection of a retired session. Archived red evidence fails with zero rows; green passes. Preserved logs record five controller tests, three model tests, strict all-target Clippy, and fmt passing. These logs were inspected; no tests, UI, service, ETW, registry, fault, or other runtime actions were rerun.

Finding 1's remaining Automatic-selection fence case is outside this correction and remains open. Real DPI/service/network/session acceptance remains separately pending.
