# 50 + 55 staging composition audit

2026-10-25. This is a staging composition, not canonical integration or ticket acceptance. No build, test, native/UI, system, service, network, or user-data operation was performed by this merger.

## Fixed parents and composition

- Managed tree: `C:/Users/ctrls/.codex/worktrees/rewrite-batch-20261025/TrafficMonitor-rs`, branch `codex/rewrite-batch-20261025`.
- Merge source commit: `5b64bc502188ee019df84797ca9e18ea3561ddba`; tree `dfa3606033d1f4b1e0d98b5fd979e4a618186a92`.
- First parent: final55 `bbbd47ca9c6755f9018435512c1aa247e1844c31`, already containing canonical documentation commit `e3925f81fea1600b04e54e0a2cce33f5cafaa609`.
- Second parent: final50 `d63fb961ba0a3576b88717de31aeea1626993ebb`, containing original preference/recovery/import changes, the `b48e8bb` dialog-readiness fixture and the final localization-cleanup fixture.
- Common merge base: canonical `6ce43205d02db884c7d912e4fc357fccf2dd25c4`.
- Root owns the single final-composition gate. Earlier root gates at0b and3c failed and remain preserved; no passing full combined gate is claimed here. No ticket was closed and canonical was not changed by this composition.

## Conflict inventory and parent preservation

**Manual conflicts: zero; manual resolution hunks: zero.** Git automatically intersected only `src/desktop.rs` and `src/localization/english.json`. The index had no unmerged entries. Git staged/final diff checks passed.

All10 paths changed exclusively by55 and all11 paths changed exclusively by50 retain their respective parent blobs exactly, including both corrected50 test fixtures, floating/import behavior and55 native-view/theme/fallback tests. No43/51/53 or10-tool candidate was merged.

The desktop diff against first parent is exactly50's floating commands, live-state menu checks, four opacity choices, bounds switch, owner-based recovery, apply-then-save and truthful partial-persistence feedback. The diff against second parent retains55's shared theme dispatch, `Rc` owner retention with released borrow guards, import/Options application, native-view construction and dialog navigation. These changes occupy distinct paths within the file; neither parent's behavior was replaced. Final desktop blob: `123c073bfba106c578792122c91eaf9f6a740d5d`.

Both English catalogs parse with duplicate-key rejection. Parent entries1227 and1230 have no conflicting shared values; final1241 entries are their exact union, and all non-entry catalog metadata is unchanged. Final catalog blob: `6e81b2ed71e8f85852d8b5e3a2fcad9d35fa4b97`.

Final55 differs from reviewed runtime `2ca83097d96f22c86944c7512b9d292a24d537b4` outside Markdown only in the two reviewed Drop SAFETY comments. The diff was checked directly: synchronous brush use retains no DC selection; the correction changes no Rust statement. The canonical README and51/53 claim chronology from e392 remain inherited intact.

## Review and evidence identity

Original50 feature dual reviews/closures and the b48 fixture dual closures were checked during the prior read-only preflight. Original manifest `BA9A40689567ED4A9369EC6CB5D93889736CFAE12E9B18C9556D445B228D708F` matched all46 records; b48 manifest `A29703339080B363055E6B771F89AAB7703C7F1DC2BDCD43C94CFD3AE6861DB5` matched all47 records. Their raw failures and frozen artifacts were not rewritten.

The final language-cleanup qualification is authoritative: [26](E:/RIIR/TrafficMonitor-rs-notes/ticket50-language-cleanup-diagnosis/26-evidence-qualification-addendum.md) withdraws probe15 entirely as reversal and baseline evidence, preserving historical24/25. Actual RED13, compiled joined-thread GREEN14 and the separate fresh final19/20/22 trail support the narrow fixture correction. No reversal result is claimed. All49 old artifacts and32 supplemental metadata hashes/sizes independently matched. The current executable/fingerprint hashes remain audit-time observations. Final localization fixture blob `dc6638d066f6995b04b3e39976830d6fe36822fa` is inherited unchanged.

Verified independent closure hashes:

| Report | SHA256 |
| --- | --- |
| [50 language Spec qualification closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-language-cleanup-qualification-closure.md) | D71FE83A7AE2CA16407520725587E58EE9725465CEFE3D0C062F0F4F6C353191 |
| [50 language Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-standards-language-cleanup-closure.md) | 35A67B45AE8211D953A6D5A7EB9BC3BC3F8D5C6845E79F61D6B0A98A4A284B24 |
| [55 Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket55-spec-closure.md) | F6D6A9D200D73427298B1398C1E2E221C10DDD711DF9A2C09C51D0AC9522D810 |
| [55 Standards comment addendum](E:/RIIR/TrafficMonitor-rs-notes/ticket55-standards-comment-addendum.md) | BB17FD75BE1F751B1473492F37CAD583FDA05A7E5637A3705CB7DC9332E2EAA7 |

The55 original manifest `70E93FDE1E23C76402CE84AF13862D0865D75A4F6208CCD1BAD019037D35FE09` and fix manifest `03264DE21086AF58DB2C031432FB6A25F669A51F43AD48407AE71AACCB914184` matched their16 and12 immutable log/report records. Mutable build-cache executable entries are not frozen artifacts or fresh verification. Original reports and manifests remain unchanged.

## Source identity and acceptance limits

Final composition has1100 non-Markdown tree rows; SHA256 `5F61D0530F1B5B439D596FF86E37E1739A9915334C8D16AF1284D07BD83F35D5`. Algorithm: Git `ls-tree -r` rows in Git order, omit paths ending `.md` case-insensitively, join with LF including final LF, hash UTF-8 bytes. Any following audit-document-only commit must preserve these rows exactly.

50 still awaits root gate and formal merge/AC audit. Its private HWND144-DPI/API/reference evidence does not claim input-desktop DWM composition or a new display matrix. 55 remains in-progress: original P2 is closed, but actual System-theme transition evidence and formal20/19/10 dependencies remain open. Tracker counts remain31/55 (original mainline31/48). This audit records source composition only.
