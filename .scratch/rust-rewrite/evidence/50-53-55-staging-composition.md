# 50 + 53 + 55 staging composition audit

2026-10-25. Staging only; canonical integration, root gate and formal ticket acceptance remain pending. Initial composition used only Git/source/hash inspection. Root subsequently authorized the one private integration case and targeted checks below; no system-theme/DPI, current-input-desktop, Shell/Explorer, service, network or user-data operations occurred. The previous [50+55 audit](50-55-staging-composition.md), merge5b64 and receipt0c658 remain unchanged in history.

## Fixed composition

- Tree: `C:/Users/ctrls/.codex/worktrees/rewrite-batch-20261025/TrafficMonitor-rs`, branch `codex/rewrite-batch-20261025`.
- Feature merge `a1afa3f48e4863f129337883c9d842f4d5ddbe3b` has parents previous50+55 `0c65836ecb6cd8f8f078dc80ea6df2960a8602ae` and final53 `b16dc9ead0d70ff3d0d82b061c431719d178438c`. Their common base is canonical docs `e3925f81fea1600b04e54e0a2cce33f5cafaa609`.
- Following merge `650e2947e8e789eff5cd57c8dd4f807fcbb98dc2` has parents a1afa3f and canonical `21d587a0cbf780c366e72896387efaa0fc7b2b2c`; it adds only README and ticket52 claim Markdown. No other candidate was merged.
- Root retains the single final-composition build/test gate. Earlier0b/3c failures are preserved and no passing full combined gate is claimed. No ticket was closed; counts remain31/55 (original mainline31/48).

## Manual hunk and automatic intersections

**One manual conflict:** `src/desktop.rs`, `WindowState` fields. Previous55 changed `process_ranking` to `RefCell<Option<Rc<ProcessRankingWindow>>>`; incoming53 inserted `skin_theme: RefCell<SkinThemeSettings>` and `skin_theme_store: SkinThemeStore` adjacent to the old ranking declaration. Resolution retains both53 fields and55's `Rc` ranking owner. No other line required manual resolution. All merge/base conflict markers and unmerged index entries were absent after resolution; Git diff checks passed.

All17 paths changed exclusively by the prior50+55 side and all6 changed exclusively by53 retain the respective parent blobs exactly. Four shared files received inspection against both parents:

- `desktop.rs`: adds53 effective/manual skin selection, theme store and retained promotion, translated feedback and non-saving theme notification path; preserves50 command dispatch/apply-then-save/recovery and55 shared process-theme owner/dispatch/fallback integration. Final blob `9335882c9d0a97f61e5e4a58f6a9075da021c0b8`.
- `floating/native.rs`: adds53 transactional `set_skin` replacement while retaining50 validation, apply rollback, global alpha, per-pixel alpha, bounds/WM_MOVING policy and owner recovery. Final blob `6f00063bb0160f98078370d560d3c6fc788a5e94`.
- `host_settings.rs`:53 adds its separate authorized retained-theme promotion;50's optional native preference protection and recursive Windows-error reporting remain. Final blob `a0dd2223ba886422f8c2b322d050c9624dbe281a`.
- English catalog: parent entry counts1241/1225 produce1250 entries, exactly the entry union with no duplicate keys or conflicting shared values. Final blob `5377c1444d62d8ce33acd6b1e8faadf3670768a3`.

## Skin replacement interaction with50

The composed `set_skin` loads a candidate before replacing the owned skin, snapshots the full current `FloatingSettings`, and on native style/layout failure restores both the previous skin and that snapshot before reapplying styles/layout. The snapshot includes50's `opacity`, `allow_outside`, position and DPI. It does not construct defaults or save a new floating choice. Restored styles use the current global alpha; restored layout retains the composed allow-outside constraint and PNG blend-alpha path.50's separate `apply` rollback and `recover` fullscreen reset/default-position behavior remain intact.55's native process-view fallback resources and diagnostics remain exact inherited blobs.

Root then approved exactly one joint case in the existing private native harness, committed as `80a1ece8e1c38ed621b43cc206773c6dfefc0c31`. It chooses60% opacity and allow-outside=true at(-9000,-4000), switches BMP→PNG→BMP successfully, then attempts the existing zero-width PNG rendering failure. Full `FloatingSettings` equality is asserted after each switch and after failure; geometry and BMP live alpha153 must survive rollback. Recovery must produce a visible window wholly inside its work area while all settings except recovered position remain equal. The original native test assertions remain; `preferences.clone()` permits the additional assertions without moving the existing policy value. No production source changed. This verifies composed existing behavior; no new TDD RED is claimed.

##53 evidence and original review chain

Original implementation `64697b163fdcf3ab9c58d280965876b1d6683a28`, original evidence0c30df9, locale correction `9161589309f53ab4b557da6539d15ec9c97bba45`, finalb16 are preserved. Final versus locale source changes only the locale-evidence JSON. The original Spec P3 concerned catalog bypass; its closure routes captions and built-in feedback through the existing catalog while preserving literal path/error arguments. Both original reviews and both narrow closures remain unchanged.

Exact Git-LF/author manifest hashes are `9299330477F31A4D0FA4F573CD98C6A5E39C429A034088ECD0890E0D6211B3A6` and locale `9D6F6D74B4C9344E12FE21D94EAFEE1CD1D5176B006EB1039B7427593CE8B383`. Staging checkout usesCRLF: the respective working-file hashes are `DBA3E0A72EB30CC9DB8C768B8B316128B6B4F006441CAAF71DA6F370F04C01C7` and `B79D93A1AD48710A9E35B4CFE0EACB720D511128537D970AE43A9D1539C151BF`;67/51 added CR bytes fully explain the difference. Git blobs remain identical to incoming53. All11 original and7 locale immutable logs match sizes/hashes. Mutable target EXE paths are rebuild outputs and are not frozen evidence; the locale manifest explicitly supersedes the original executable identity.

Verified review SHA256: [original Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket53-spec-review.md) `7F7D73046DB46D8DDE4D6FA876498AA7C0B2B031E5DED637CE25DC79D204CC2E`; [original Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket53-standards-review.md) `BEF96DC56613B9A19F985CF2596A621B40DAF6824D2AEEE77867D358C64A8A90`; [Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket53-spec-closure.md) `62FB1E72365E7D28FF587F9C57886A1972EB7EB49950FCE86FC19380985DF8F6`; [Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket53-standards-closure.md) `0429E621C9F76CD50B42DB9073AA46C6F92E686529312D714F6CCB875527C3E4`.

Original evidence reports10 top-level tests (4theme+6legacy); locale correction reruns4 theme tests, not an additional four independent acceptance cases. Private actual HWND DPI144 and synthetic theme values remain distinct from actual OS-theme/DPI changes. Production parent theme dispatch was source-wired/compiled but unexecuted. No new matrix or formal53 closure is claimed;55 actual System transition and formal dependencies remain open, and50 still awaits root gate/AC acceptance.

## Source identity

Botha1afa3f and650e294 have1104 non-Markdown Git tree rows, SHA256 `7B9538C7D4141757CDC8BD439D3A6F11CDEECDF8A91B8E540FFF1F960ABED5FC`. The authorized joint-test commit80a1 changes only `tests/theme_skins.rs`; its1104-row digest is `19D94B5AD825BB0E53FE4E5D60B26387FFFFCD967B101EDFE1CEA0CBABD52EC8`. Algorithm: `git ls-tree -r` row order, omit paths ending `.md` case-insensitively, join UTF-8 rows withLF including finalLF. The following audit-only commit must preserve the80a1 digest. The two53 evidenceJSON files are intentionally part of this non-Markdown identity; no global non-Markdown equality with original646 is asserted.

## Authorized joint verification

Exclusive cache `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`, `CARGO_INCREMENTAL=0`, jobs2, locked/offline. FastCtx background startup failed before a log or matching cargo process existed; direct `pwsh -NoProfile` sessions then ran the captured commands. No damaged global job record was modified.

- Exact native case: `cargo test --locked --offline --test theme_skins -- native_skin_settings_and_synthetic_theme_targets_use_existing_bmp_and_png_renderers --exact --test-threads=1 --nocapture`.
- Selected strict check: `cargo clippy --locked --offline --test theme_skins -- -D warnings`.
- Format check: `cargo fmt --all --check`.

Initial exact case and selected strict check exited0. Initial format check found only two wrapping changes in the added test; its failure log remains preserved. After those whitespace corrections, all three final commands exited0. The exact case is one top-level pass/zero failures; its child repeats that same test, not an additional independent case. The harness still has four top-level tests; only this exact native case was executed for integration verification.

Actual private HWND DPI was144. BMP/PNG/BMP bounds at(-9000,-4000) were261×61 /348×160 /261×61. The invalid target returned `图片尺寸必须为正数 (0x80070057)`; full preferences and pre-failure bounds remained equal, with live BMP alpha153. Recovery produced bounds(20,20,281,81), wholly inside work(0,0,2560,1540), with alpha153 and60%/allow-outside=true retained. Actual OS-theme changes and production parent dispatch remain unexecuted; the PNG step proves native API update success and logical preservation, not input-desktop/DWM composition.

Final test Git blob is `d5dbf10ecb9b28bfd1d10d145f52b13710b5d4d8`; observed working-file SHA256 `A1DE7A6922837BFCF67F19F14F2BA8AC1034F959C543E548D7B81480873B7745`. The final test EXE at the mutable cache path `debug/deps/theme_skins-037be8f53da97ce7.exe` was3,590,144 bytes, audit-time SHA256 `2C6DA52EB362F4E41B305CC96C0B5FBD72B52669E9F9FFAE80F121CF3F5404C2`; no frozen EXE or build-wide identity is claimed.

All logs below remain in `E:/RIIR/TrafficMonitor-rs-notes/`:

| Log | Bytes | SHA256 |
| --- | --- | --- |
| root-staging-joint-tests.log | 3057 | 215DE08859F4ADB3BF546AD9B5ACC2AB5F9AFCBEB40BB1B2B0400AE1163B9DA7 |
| root-staging-joint-clippy.log | 187 | 208F3A2A2EE041878E05B278158DBFF787061079316B9839D2BF24109DED52D6 |
| root-staging-joint-fmt.log | 1052 | 2F19E8445E685F81F9ECD4EFE21C7CD734B8A5E8C3B1B2A982A9BD820C6A0C53 |
| root-staging-joint-final-tests.log | 3057 | 2344879D62AB96F3071044A3E4C083CF56036263988EAC2DDFDC66E72D385080 |
| root-staging-joint-final-clippy.log | 187 | AE717306DC031CC804DCF647110B4060A5253FCEEB354AF6C826B7DB4E3422DA |
| root-staging-joint-final-fmt.log | 0 | E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855 |

Root will arrange independent narrow review of the added test. No full suite, root gate, canonical integration or ticket closure was performed here.
