# Ticket 13 independent Spec review

Reviewed immutable candidate `c2f1c74e5459522705f48fd810e085a2d6edbbfb` against exact base `4105979d9883d3e9eec9df0febaee87ed517cefc`, the single commit `Add asynchronous lifetime-safe process connection details` (12 files,2015+/22-). No builds, tests, GUI/native/network/service actions were performed.

**Actionable findings: none. Missing/partial code requirements, wrong implementation or scope creep: none identified.**

Issue13:19–23 requires member PID/path/endpoints/state, consistent counts, dynamic lifetime-safe updates and explicit nonblocking failures. Independent TCP/UDP IPv4/IPv6 owner-PID tables include listeners and quiet endpoints; they do not derive counts from ETW byte flows (`connections/native.rs:287–385`). The all-interface scope is explicitly labeled. UDP remote/state remain `*:*`/`-`; IPv6 scope IDs and recognizable TCP state text are preserved (`connections.rs:21–51`).

Each target is opened and matched to its expected creation time before table reads, with the owned handle retained across all four tables; liveness/birth are checked again before attaching path/rows (`native.rs:99–145,358–379`). Incomplete/reused/exited identities become unavailable, not a verified zero. The background worker refreshes retained quiet targets about every3s without a new traffic observation; session retirement suppresses late publication (`worker.rs:45–72,93–138`). UI performs no native table query, consistent with spec:37 “UI 消息循环不等待采集或服务响应”.

Member counts derive from the same complete row sets displayed by details; group totals propagate unavailable members. Session/freshness/availability gates clear stale details (`process_details.rs:207–221,304–353`). Partial tables, path errors, eviction and byte truncation have visible status; bounded IPC trims connections without altering traffic/attribution. Expansion, member switching, refreshing, collapse/close and minimum-size panes use the existing production window/controller ownership. No extra lease, DLL layer, history or geographic lookup was added; geography remains39.

Inspected targeted source and existing logs covering model failures/reuse, four local-only native endpoints and closure, quiet refresh, target eviction, real-pipe escaped maximum-budget delivery and private production-window switching/unavailable/minimum layout. These do not establish visible desktop or actual OS DPI acceptance. The frozen final broad suite was still running when assigned; it is not assumed passed here.

Issue13:15 explicitly permits implementation before11's remaining manual acceptance while holding closure. That dependency is not a missing13 code path;11/13 manual conditions and actual desktop acceptance remain open, with progress in-progress.
