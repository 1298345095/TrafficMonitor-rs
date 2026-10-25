# 52/54/Linux-peer staging composition audit

2026-10-25. Staging-only source/evidence inspection. No tests/builds, native/Shell/SCM/current-desktop, SSH/listener/transfer/network, route/TUN or system operations were performed. Target49 was not used. Canonical remains accepted tracing `f06d18a6f40ab066702941912de208c412663402`; this batch has no passing combined gate yet and no formal closures. Counts remain35/56 (original mainline31/48).

## Fixed lineage and conflicts

Tree `C:/Users/ctrls/.codex/worktrees/rewrite-batch-20261025/TrafficMonitor-rs`, branch `codex/rewrite-batch-20261025`:

- Fast-forward previous6ec→accepted canonicalf06→reviewed52 `0b937e44d0b4a4e2825c3eee6c60cfa1282ceff5`.
- Merge `bc69010cfed1857339ecf667c126a959e7f50bcc`: parents52final0b937 and reviewed54 `d3912137b0d6a1575d13187444e6792a7367e937`.
- Merge `5da5d087e8ee0f1f566cb95d2421e041c9e53660`: parentsbc69010 and reviewed10 Linux-peer preparation `712da736ca33c653c32474466afdda817c8285fe`.

**New manual conflict hunks: zero.**54 automatically intersects only `src/desktop.rs`, `src/lib.rs`, English catalog. Peer preparation has no shared changed path with52/54. Git index had no unmerged entries; staged diff checks passed.

52's earlier author composition had eight reviewed manual hunks, not new work by this merger: six desktop unions (tray/theme imports; tray/task-manager IDs; one floating apply/save then tray reconciliation; both tray/skin runtime imports; tray/shortcut startup; tray/shortcut dispatch), one host-settings receipt-order union, and one catalog union. Their inventories remain in [composition-ab9](52-tray-icon-preferences/composition-ab9.json) and [composition-f06](52-tray-icon-preferences/composition-f06.json); none was rewritten. Subsequent tracing composition was conflict-free and preserved the declared nine52 source/tree objects, independently checked at final0b937.

## Exact component preservation

Actual merge base for both merges is acceptedf06. Against that base, all20 paths changed exclusively by52 and all16 paths changed exclusively by54 retain their exact parent blobs. For peer merge, all39 prior52/54-exclusive paths and all6 incoming-peer paths retain exact parent blobs. Accepted tracing's complete eight-file manifest set remains byte-identical by Git object: Cargo.toml/lock, diagnostics/pipeline, crashes, diagnostics/crash tests and diagnostics document.

Shared desktop diff against52 is exactly54's independent process-data timer4, revision-aware details refresh, committed import refresh-settings reload, removal of the old base-timer details refresh and timer teardown. It retains existing timers1/2/3 and tray callback/menu IDs43500/43501/43502/43510–15. Service-panel controls remain owned by their separate panel. Both lib exports are present. English entry counts1311/1305→1326 are an exact parent union, with duplicate-key rejection and no conflicting shared values; peer adds no catalog changes.

Final key blobs: desktop `632763ca0a343a79d489ea056ae435729357affc`; lib `7193577c24d58be95726e9f04a27d8784b0949a3`; English `f5f6cf885934e0321bd3600264a0989b0b7dbf61`; host_settings `7308cd3da85a4da589081d2c1369de1b46422d54`; controller `c6fb36ea8c95e69c8690f357bcc2329dcb4d989e`; history worker `92b04518173b8adfcf3441ba7c2e292045cab006`; tun_fixture `7d8b7839f56d9371de4c114cbaa9f03f7ba023df`.

## Callback, receipt and admission interaction audit

52's host-settings source remains its exact reviewed blob: all three per-host shortcut loops survive, current shortcut receipt writes finish before fresh tray promotion/reload, invalid old-index diagnosis survives native precedence. Tray accepted registration/version/revision state and completion diagnostics, callback validation and HMENU ownership remain exact reviewed component files.50 alpha/bounds/recover,51 shortcut/MoreInfo process payload,53 theme selection/rollback and55 Rc/fallback are preserved by that reviewed composition.54's additions do not replace these blocks.

54's controller/history/import/service/refresh files remain incoming exact blobs. Inspection using the Rust concurrency guidance confirms `begin_admission` clones a bounded sender under a short lock; its token is scoped to the current nonblocking IPC read/batch. A real Full result retains the exact observation, invalidates the visible projection, and only then blocks on the background publisher after shared/UI locks are released. UI shutdown closes new admission without discarding the accepted batch's drain; no token is retained into unrelated Manage work.

Paused updates advance the public view revision and coalesce, clear live TCP/ranking/details rates and retain cumulative data. Desktop consumes that revision through its new timer, rather than leaving stale cached rows live. Delayed admission advances retained counters/sequence/epoch once after success; original receipt time and capture timestamp govern live recovery. `resumed_observation_at` delays only local observation checks; it does not change native heartbeat timestamps or certify stale capture health. Only recent Available/live data completes healthy progress. Queue32, bounded IPC, duplicate/retired-session/source fences and existing fail/stop ownership remain.

Both components continue using accepted Event/RunLog calls. No accepted tracing backend/schema/receipt/flush/rotation code or Cargo pin is changed. Refresh applies to actual request/publication/admitted interval flow, not just a UI redraw period; physical cadence/B/s/load verification is still outstanding.

Peer preparation changes only the six declared external-tool/receipt/vector/document paths. Linux receipt identity stays separate from native Windows capture-target construction: legacy/new Windows birth validation and native target fences remain; Linux numeric-birth surrogates are rejected. The fixed framing, one accept, original45-second deadline/first-byte deferred limit and one-Arm/bounded-reply rules remain. No controller client, route manager or remote execution helper is added.

## Review and evidence identity

52 composition [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket52-composition-spec-review.md) SHA `B8AED0827818896E7F1E5EC9C4EC856CE246C8870BE7EC9F9E5E54142590BF9F` / [Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket52-composition-standards-review.md) SHA `3E5B948FDED054317CBF637121C727B6DA996AAC70FC5780B2E464AECCF9AE76` are PASS. Original two Spec P2 and Standards menu-owner P3 have their separate PASS closures. Author-byte composition JSON hashes are `92CE7B2024F5D8553ED61A1363FABFD9CC293F71B4CD70B6D754EBC321AC7C03` / `3941FBA847D6D3BF469C3CDC8DD1EEDFD51B3E63BD49376DE2BEC237D00F7660`; all7+4 referenced logs matched. Original manifest `F24EDB30D1D5398ED0D65B0D0F43C91773E700342673596F3DA60A3CDAEB2AD2` and fix manifest `45BBCABE1982B23F08C9079C32BD6F356C3B5D8C63FA1211DBC96484FC13C983` remain unchanged. Prior42 focused passes and later2 necessary tracing cases remain separate, not a full gate or physical Shell acceptance.

54 original history-loss P2/helper P3 closures remain preserved; the intermediate Spec closure introduced the stale-projection P2, subsequently closed by [admission-health Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket54-spec-admission-health-closure.md), SHA `E01843F79E216CEB525776FE8F8FFF97ECDF571911C5AAF28BD7C902A7DC2B31`, and [Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket54-standards-admission-health-closure.md), SHA `D901635D3497764CD7B50BC60F41362097C1AD61BFD63F5A8DCE84B392A6EAC3`, PASS0. [Final manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket54-admission-health-manifest.txt) SHA `4255D8155C37C744802C00F62EA89F495E2C282CDB1B0D0559B76065473B8BD7`: all26 listed source/log/preserved-input hashes and tested/canonical object entries matched their fixed author source. Read author evidence reports91 targeted passes; long-wait RED/green retains40/8000 once, stale rates unavailable, fresh41 reaches8200 without false health. No targeted cases were rerun here.

10 Linux-peer [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket10-linux-peer-spec-review.md) SHA `6EDA2AF54E81E10BB5CA5891540B8DA88C03426AA2E30BB2F0A91E1993CA7811` / [Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket10-linux-peer-standards-review.md) SHA `4A86F90C261666A7C9C33EE8057E32DB59AB547D8FB94BDFA015E6E05BE7F034` are PASS. [Handoff](E:/RIIR/TrafficMonitor-rs-notes/ticket10-linux-peer-handoff-712da736.json) SHA `291739DB66E136B007B99BB9A11A62226D6D92A96CDA7C6241BBD95B2E7AB183`: all29 file hashes and6 component equivalence blobs matched. Local pure/vector and previously authorized Windows loopback evidence does not establish Linux receiver execution or TUN traversal. Mutable helper artifacts remain snapshots, not a new frozen package.

## Source identity and outstanding acceptance

Source merge5da5 has1175 non-Markdown rows; SHA256 `1EA49DA8EAB0AD98CDDFDD91062185016DD1408EB8DDB59ADA508E9B990FEF78`, tree `e6c52f21272a60d26c341fc1f2da13eb2d0f36e5`. Algorithm: Git `ls-tree -r` order, omit `.md` paths case-insensitively, join UTF-8 rows withLF including finalLF. Following audit-only commit must preserve this digest. Accepted tracing's eight blob identities, old461/453 gate receipts, previous failed gates and probe15 qualification remain untouched.

52/54 six original ACs and10 AC list match acceptedf06 unchanged;35/56 resolved and all formal dependencies remain.52 still needs physical Shell/Explorer/theme acceptance;54 still needs authorized physical publication/B/s/load and unresolved43/20 dependencies;10 AC3 remains actual TUN/provenance work. The [Linux usage constraint](../../../docs/testing/tun-linux-peer.md) retains **read-only SSH only**: no upload/execution/listener/transfer is authorized by this source merge. Actual Linux/TUN/route/SCM/current-desktop/system-theme/DPI checks were not run.

Root will arrange narrow integration review and a new full combined gate. No existing accepted tracing gate is reused to certify these changes, no ticket is closed, no new ticket is claimed, and no worktree/branch/cache/evidence is cleaned up or archived.
