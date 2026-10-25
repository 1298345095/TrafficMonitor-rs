# First batch staging composition:50/51/53/55 +43 backend +10 helper

2026-10-25. Staging source audit only. This grant ran no builds, tests, collectors, native windows, service/network, current-input-desktop or system operations. The earlier authorized joint private-window verification is preserved separately in [50/53/55 audit](50-53-55-staging-composition.md); it is not a full-composition result. Root owns the one complete combined gate. No ticket was closed and canonical was not written by this composition.

## Fixed merge chain

Staging tree `C:/Users/ctrls/.codex/worktrees/rewrite-batch-20261025/TrafficMonitor-rs`, branch `codex/rewrite-batch-20261025`:

| Merge | First parent | Incoming reviewed parent |
| --- | --- | --- |
| `54e8e382ce2ac5c5d669b70962c363fd4b9d9de1` | previous50/53/55 receipt `3684ff72f9daa900869ab53d9152107089b63ac3` |43 `fbce4ca8ce85bb5ab215aae7fbc958bb2ca6435b` |
| `2b61ac7a5764acce1a8e1c37f151b6f10ce87fcd` |54e8e382 |10 helper `baeaa5cca2c0064926543e2ba33d95913a94d3ce` |
| `8d51f23e22fa0d748e24dc162b34356b7b5f3b76` |2b61ac7a |canonical docs `ed0929ecb0215d5311e80e55ec99757d5cec8686` |
| `170f1fa5547da3598a14d3bc3a9cdf77b121c8e2` |8d51f23e |51 `db79d3f341ff77106965e5cab0d50d51859b2b55` |

The canonical merge adds only README/ticket54 claim Markdown;52/54 implementation branches are excluded. Previous5b64/0c658/a1afa3/650e294/80a1ece/3684 receipts remain in history. Final README exactly matches canonicaled092. Counts remain31/55 resolved (original mainline31/48). Original AC lists for10/43/50/51/52/53/54/55 match canonical exactly, including seven open43 ACs and six for each other listed ticket; Status/Blocked by were not changed.

## Every manual conflict

This grant had four manual hunks; including the already-reviewed53 `WindowState` union, the batch has five. No wholesale side selection was used.

| Merge/file | Hunk and resolution |
| --- | --- |
| Earlier53, `src/desktop.rs` |Retained53 `skin_theme`/store fields and55 `Rc<ProcessRankingWindow>` owner; preserved in the prior joint-review receipt. |
|43, `src/localization/english.json` |Top-of-entries insertion conflict: retained the distinct50 preference keys and43 UDP capability/diagnostic keys. |
|51, `src/desktop.rs:245` |Both parents inserted methods at `impl WindowState` start. Retained55 `apply_process_theme` with its own complete braces, then all51 shortcut methods. Both groups independently match their parent text exactly after the union. |
|51, `src/host_settings.rs:1481` |Both parents appended import-preview logic at the same position. Retained the complete50 optional-opacity/bounds native-protection loop, then the complete51 per-host shortcut preview/native-protection loop. Each block matches its parent text exactly; existing ReplaceChanges notice continues to protect explicit50 choices. |
|51, `src/localization/english.json` |Top-of-entries insertion conflict: retained previous preference/UDP keys and all distinct51 shortcut keys. |

All unmerged entries and conflict markers were absent after resolution. Git staged/final diff checks passed. No extra source implementation or test was added in this grant.

## Exact component preservation

For each merge, compared changed paths against its actual common ancestor and verified every exclusively changed path retains that parent's exact blob:

| Incoming | Prior-exclusive paths | Incoming-exclusive paths | Shared paths |
| --- | --- | --- | --- |
|43 (basee392) |29/29 exact |14/14 exact |English catalog only |
|10 (basee392) |44/44 exact |3/3 exact |None |
|51 (base21d) |43/43 exact |14/14 exact |desktop, floating/native, host_settings, English catalog |

43's backend/service/module/test files therefore match fixedfbce exactly.10's example blob is `fc8434d132006155ebc6cb46165640098d876430`, exactly the peer-wait handoff.51's dispatcher/store native-control/module/taskbar/tests match fixeddb79 except the declared shared files. Shared-source inspection against both parents confirms:

- 50 opacity, global/per-pixel alpha, allow-outside/WM_MOVING, apply rollback, recover fullscreen reset and truthful apply-then-save feedback remain.
- 53 full skin/settings rollback, effective versus manual selection, non-saving theme notification and retained-theme promotion remain.
- 55 `Rc` view ownership, released borrow guards before native theme calls, resource-failure fallback and diagnostics remain.
- 51 MoreInfo retains `content_with_processes(snapshot, ranking, show_name)`, filters only CPU/memory according to compact/large, then applies today-traffic and shared appearance formatting. It does not substitute plain base content for process payload. Floating and taskbar double-click messages remain distinct; process/ranking guards are incoming exact blobs. The automatic native merge changes only the message import/post while preserving50/53 view logic.
- 51 shortcut import/activation/commit and per-host native protection coexist with50 preference and53 theme promotion. Windows error aggregation retains50's recursive extraction and adds51's separate shortcut outcome.

English JSON was parsed with duplicate-key rejection.43 union1250/1229→1263 and51 union1263/1243→1290 are exact entry unions; no shared key has conflicting values. Catalog metadata matches all parents unchanged.

## Review and evidence identity

Both narrow joint reviews are PASS. Verified SHA256: [joint Spec](E:/RIIR/TrafficMonitor-rs-notes/50-53-55-joint-spec-review.md) `B4FFA16499D2DBCFE47F7C0FB48A23F9115D306842A0EC71AEF66CF7998FDBBE`; [joint Standards](E:/RIIR/TrafficMonitor-rs-notes/50-53-55-joint-standards-review.md) `2AE763323DED5EF5F6B26E9A34747EABC80B67E15617656EFCC994722EEF4E6D`. Prior feature reports/closures and both failed root gates remain preserved; this audit supplies no new DWM or full-suite claim.

43 original manifest SHA `F75E47D9A1CDFE0A2510F5D78FC1BB5A751310FAC43001361DC390F5FEEF8753` and fix manifest `D47A94C638227E9962FF6A3D42A08BDA0AA616B42A4A20E316A5453A5391C081` match. All1104 listed source blobs in each manifest match their pinned original/fixed trees;40 original logs,8 fix logs and2 original report hashes match. Original Spec twoP2 findings and their [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket43-spec-closure.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket43-standards-closure.md) PASS closures remain distinct. Native raw receive/ETW recovery, throughput/load, TUN provenance and formal42/41/10 dependencies remain open; offline results do not complete43.

10 peer-wait handoff SHA `0C147E9A39BFB492A855A32628E6F4F0B59B9BBE99332C032BC94C482B4317F5` and all20 listed files match sizes/hashes, including audit-time mutable helper outputs. Its [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-barrier-spec-closure.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-barrier-standards-closure.md) closures preserve the original first-byte deadline, ordinary/remaining transfer caps and explicit deferred pairing. The earlier four tests are three pure-memory plus one owned-loopback protocol case, not real TUN acceptance or a frozen package/independent embedded helper BuildID. Actual TUN AC3 remains open.

51 original/final/cleanup manifests retain author-byte hashes `D8938E16B9A0DCDAA2DAECC914B8F1BB0E95D8FCEB7C68C696F585D743328E4B`, `C34897BC1CE2FD0F1F53C5BC829E2B7E1BF6A3E606E83B8DBAE214B27EDF77FF`, `CE6130625CC9EB1C1CF7AEB116EE0A7BECC9066B8FC58BAA45C1D66E9495A0DB`. Their13/13/2 source blobs match fixed4d5/6e7/ac5 commits, and24/30/3 immutable log records plus2 original report records match. Mutable cache artifacts are historical snapshots; old hashes are not claimed current or frozen. The original Standards P3 aggregate cleanup has independent [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-closure.md) and [Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket51-standards-closure.md) PASS closures.50 prior focused passes and later nine shortcut cleanup passes remain separate scopes, not a new full gate. Private96/144-DPI/reused-window adapter and inert owned-EXE results do not claim physical double-click, actual Task Manager launch or complete production-adapter execution.

## Final source identity and remaining gate

Source merge170f1fa has1116 non-Markdown tree rows; SHA256 `03D0F13AF5CB2B64BC3B45CBA1AE4135D4AEEB51F09BEAD36E92D586CF3386C3`. Algorithm: `git ls-tree -r` order, omit `.md` paths case-insensitively, join UTF-8 rows withLF including finalLF. Following audit-only commits must preserve this digest. EvidenceJSON paths intentionally participate in this identity.

Shared blobs: desktop `4da8506a21fcc226c6152861cd459bf3341e280d`; floating/native `4b4126d64e9656ce1d0051950515aa825363414e`; host_settings `b93adae35e6579aecf037c3bfe4ce745f908d366`; English catalog `65a509d000559172f5ab9cd7ccd2f21d594bf091`. The reviewed joint test remains blob `d5dbf10ecb9b28bfd1d10d145f52b13710b5d4d8`.

Root must review this conflict audit and run the final combined gate before canonical integration or any formal AC closure.55 still has actual System-theme transition/formal-dependency gaps;43/10 physical gaps remain;52/54 only their claim Markdown is present. No additional operational authorization is inferred from source composition.
