# 44: ranking interaction verification

Implementation branch `codex/ticket44-ranking-interactions` starts exactly at
`33f7997d17b5494f4b2f3a2678eab547ccd300ba` in the separate managed worktree
`C:/Users/ctrls/.codex/worktrees/ticket44-ranking-interactions/TrafficMonitor-rs`.
The ticket is resolved after the coordinator independently accepted the v3
current-144-DPI edge result. The [final six-criterion mapping](44-ranking/final-acceptance.md)
combines public/private regressions, valid v2 checks and the corrected v3 actual
tooltip coexistence. Source convergence and independent finding closures are
recorded in the [dedicated merger record](44-merger-review.md). Historical
checkpoints below retain their own source and execution identities.

## Pinned contracts

Both reference repositories were clean when checked:

- ProcessNetMonitor `45e192bad3ee275c5986f3a3194b2a8230a226a8`.
  `plugin/src/plugin_main.cpp:270–318` defines `TransparentArea`, draws no text,
  defaults width to 100 logical pixels and lets the host scale it. The options
  clamp width to 0–500 at `1861–1869`.
- `plugin_main.cpp:386–440` pins/unpins on taskbar click, dismisses for a context
  menu and allows the same right click to open that menu. `1290–1435` specifies
  400 ms hover, 300 ms leave grace, keeping the popup while traversing it,
  suppression during menus, and following an unpinned floating anchor.
- `plugin/src/tooltip_popup.cpp:644–779` chooses placement on the anchor's own
  monitor, prefers above a floating anchor, follows the relevant work-area edge,
  clamps and avoids native tooltips. `872–942` freezes movement within 32 scaled
  pixels of the popup after leaving the anchor and waits 500 ms of clearance
  before returning from avoidance. Tooltip changes alone do not cause movement.
- `tooltip_popup.cpp:161–179,258–263,946–976` provides system/dark/light colors
  and refreshes scaled resources when DPI changes. The Rust popup remains a
  per-window PMv2/no-activation window; the main process manifest stays unchanged.
- `plugin/src/detail_window.cpp:1253,1280–1284,1342–1399` identifies exact JSON
  keys `transparent_width`, `popup_enabled`, `show_speed_items`, `color_mode`.
  Color values 0/1/2 mean system/dark/light. `GetTooltipInfo` at
  `plugin_main.cpp:949–954` uses `show_speed_items` to include process information
  in the host tooltip. Unknown JSON values remain ticket 20's retained data.
- TrafficMonitor Lite `930f17533d6098989ebad62f210aa97d75ef174b`.
  `TrafficMonitor/TrafficMonitor.cpp:136,228,343,395` reads/writes independent
  `[config] show_tool_tip` and `[task_bar] show_tool_tip`, default true.
  `CommonData.cpp:117–138` serializes the exact comma-separated plugin IDs.

The approved public seams are `RankingInteraction`/`PopupAvoidance` decisions,
`popup_position`, ranking settings load/save and exact no-I/O legacy conversion,
`HostSettingsStore` import/promotion, and the native view/window interfaces.
No production source hooks, raw snapshot queues, extra collectors, IPC sessions,
or collection leases were introduced.

## Implemented surfaces

- An optional taskbar entry is a separately owned layered child next to the
  existing monitor rows. Alpha 1 is visually transparent while retaining layered
  native hit testing; alpha 0 would pass clicks through. Width is configured in
  logical pixels and scaled once to the taskbar's DPI. The entry has no metric
  text and works with no selected visible process rows. Existing item order and
  typed display records remain separate from this region's width metadata.
- A 100 ms UI observation uses only owned floating/taskbar HWNDs and the same
  published ranking model. It does not mutate input. The transient popup does
  not activate; explicit options use a normal keyboard-operable window. Context
  menus dismiss popup and native tooltip synchronously. A non-input desktop has
  no observable cursor and dismisses transient UI without making exit fail.
- Native `tooltips_class32` text is bounded to 499 UTF-16 units plus NUL, with
  process information separately switchable from the host's per-window tooltip
  switches. Popup avoidance reads visible native tooltip rectangles from this
  process only and preserves the source's approach/clearance rules.
- Popup creation and physical geometry use temporary PMv2 scopes and restore an
  unaware caller. Anchor relocation first selects the anchor monitor, then reads
  the popup's actual DPI rather than inheriting a parent's virtual 96 DPI.
  DPI changes rebuild fonts/control geometry and re-clamp to the anchor work area.
- Independent native ranking settings keep version-1 compatibility and provide
  transparent-area/width, popup, tooltip and color controls. Existing name and
  selected-monitor preferences are preserved. The tray menu always exposes
  ranking options, including when popup/transparent entries are disabled.

## Import boundary

Host imports apply only exact `TransparentArea` and the two documented
`show_tool_tip` keys, retain unknown plugin IDs, and protect newer native choices
unless explicit replacement is selected. Older authorized host receipts activate
these options once without reopening the original source. Receipt-save failure
restores the exact older native bytes (or removes only a newly created file) so
activation remains retryable. Existing process-selection promotion precedes this
group's entry annotations; unresolved display saves retain their pending prefix.

`ProcessRankingSettings::with_legacy_options` is the concrete no-I/O conversion
for ticket 20 to call later. Ticket 20 is not implemented at this frontier, so
this ticket does not invent a ProcessNetMonitor import receipt or claim to have
performed that import. Unknown plugin settings/history remain ticket 20's scope.

## Recorded red/green corrections

Canonical raw logs use `E:/RIIR/TrafficMonitor-rs-notes/ticket44-*.log`; selected
logs are copied beside this note before final freeze.

- Public tests were introduced red before implementing hover, pin/menu/disable,
  exact legacy options, placement and tooltip-avoidance decisions.
- A native fixture first failed registering its tooltip. The existing app does
  not request common-controls v6; using the v2 `TOOLINFO` layout through `lParam`
  fixed registration without a manifest change. The failed diagnostic is kept.
- An explicitly unaware caller's private native fixture caught an off-screen DPI
  resize: popup `(200,916)–(1175,1846)` exceeded work area `(0,0)–(2560,1540)`.
  After the correction, the physical 975×930 layout fits that work area and the
  caller's unaware context is restored. These are private/synthetic DPI-message
  observations, not a claim of changing actual system scaling.
- The first all-target run caught `GetCursorPos` access denied on the invisible
  non-input desktop and an incorrect failed-exit result. Transient observation
  now dismisses normally there; all six public native exit regressions pass.
- Private native controls save/reload width 246 and reject 501 without changing
  the saved preference. Forced dark paint is checked at the native pixel boundary.
  Host import tests cover fresh application, repeat/override, old receipts,
  newer-choice protection and receipt failure/retry.

## Runtime verification boundary

The first complete source checkpoint passes `cargo test --all-targets`:
**193 passed, 0 failed, 2 intentional ignored probes**. Strict all-target Clippy
passes, as does `git diff --check`; formatting was applied before those checks.
These are a checkpoint, not the final convergence/review result.

No actual desktop, service, ETW, UAC, login/Run, Explorer, network configuration,
or system DPI changes have been performed for ticket 44 at this checkpoint.
Current-desktop hover/click, tooltip coexistence and light/dark captures require
the parent-coordinated exclusive slot and an independent temporary data root.

## Released skin integration convergence

Merged released `f1c349cf6a19ca04bed1e2020d87ae757f72d20a` at `97aa095`.
`DisplayContent` keeps ticket 25's typed `DisplayValue` records and rate-first
process parts, with transparent-area width initialized to zero for every normal
content constructor. Skin and ranking import groups each preserve their own
baseline, result and failure reporting. The merged all-target run passes
**199 tests, 0 failures, 2 intentional ignored probes**. Strict all-target Clippy,
formatting and whitespace checks pass.

The extended private native fixture also passes forced light and dark pixel
checks and synthetic 144 → 96 DPI messages (975×930 → 650×620 physical pixels)
from an explicitly unaware caller. These observations do not change actual
system scaling. `44-ranking/merged25-*` retains the combined validation logs.

The earlier `f284a9f` fixture is preserved at
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-artifacts/f284a9f/ranking_acceptance.exe`,
SHA-256 `55ACA20C19244796C17D298BCEAC0210B64935A8C36C0EDA8C9C0F69B4C2C256`.
It is superseded for upcoming desktop verification. The parsed but unexecuted
`44-ranking/ticket44-current-desktop.ps1` prepares only a fresh independent
store, verifies the executable hash and every target HWND's process, stops if an
input target is occluded, restores the physical pointer and thread DPI context,
and requests normal app exit. Its planned exclusive input limit is 60 seconds;
it must run only after the parent's explicit desktop slot release.

## One authorized current-desktop attempt, preserved as failed

The user approved one ≤60-second pointer step. It ran the immutable `17a2dbe`
executable, SHA-256 `AAC2EB5D21A2B39181C46632727901684B3D8F3A327194EA9AA6C9454E9ED14A`,
from `E:/RIIR/TrafficMonitor-rs-notes/ticket44-artifacts/17a2dbe/`.
The executed helper SHA-256 was
`FC61A20B918143EDBB899F27D7A437468B7FC4EDAF6553D3D798873DE8E01139`.
Its script-only commits `9e3bf71` / `5dc904b` add a real elapsed deadline,
bounded `SendMessageTimeout` commands and five owned interior-point hit checks
before a screenshot. No focus or global-topmost override was used.

PID **3904** ran against fresh independent
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-live-store`. At actual **144 DPI**, the
180-physical-pixel transparent region matched its 120-logical-pixel preference
with only CPU/memory rows selected. Before stopping, the run passed pre-400-ms
hidden state, floating hover show, pointer traversal into the popup, 150-ms leave
grace, subsequent hide and transparent-area hover. Owned, unobscured screenshots
show the light disabled-service state. The taskbar's `CPU 采样中 / 内存 不可用`
text is not evidence of successful basic metric sampling or positive Top-5 rates.

The run **failed** at `Native tooltip did not coexist` and did not automatically
retry. Pin/unpin, forced-dark actual rendering and actual context-menu interaction
were never reached. Cleanup reports normal exit **0**, removed transparent child,
restored pointer, and **3.6738202 seconds** elapsed. A subsequent read-only process
check confirmed PID 3904 absent. The coordinator released the slot; no more real
input is authorized this round. Exact report, failed log, three PNGs and their
hashes are retained in `44-ranking/actual-17a2dbe/`; the canonical originals stay
in the independent store. This evidence belongs to old source `17a2dbe`, not the
later review corrections.

## Review corrections and private tooltip diagnosis

- Standards P3 (`3157334`): both popup and options layout now finish all fallible
  control lookups/placements before owning and publishing a replacement font.
  The previous owned font stays alive until every control switches. Removing a
  late native control and sending `WM_DPICHANGED` reproduced the old failure;
  now earlier controls retain their original, valid HFONT at both sites.
- Spec P2 (`04116b6`): the default complete 650×620 logical layout keeps actual
  DPI density while it fits. On a smaller work area only, one concrete density
  calculation fits the whole layout, fonts, icons and footer uniformly. Monitor
  awareness and 32/8-pixel tooltip margins still use actual monitor DPI. The
  exact 1920×1040 physical work area at 192 DPI reproduced bottom=1248 before the
  fix; now the popup and all four footer bounds fit. A native unaware-caller
  fixture also checks physical popup/footer bounds after a synthetic oversized
  DPI message; no system display setting changes.
- Tooltip diagnosis is a **private public-Win32 reproduction**, not a second
  live attempt. The production ranking window's tracking tooltip plus a real
  `WC_LISTVIEW` sibling create two `tooltips_class32` HWNDs. Identifying the
  ranking tool by `TTM_ENUMTOOLSW` parent/uId and explicitly activating it shows
  it immediately. The executed helper's last-class-match lookup selects the
  other, hidden tooltip. The retained log prints `native tracking tooltip is
  visible immediately; last of 2 class matches is hidden`. This establishes a
  harness ambiguity; it does not retroactively certify actual coexistence.
  No production tooltip fix was made. The first-attempt helper is preserved
  exactly as executed and must not be reused as a coexistence acceptance check.

Microsoft's [tracking tool documentation](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/ns-commctrl-tttoolinfoa)
confirms `TTF_TRACK` requires explicit `TTM_TRACKACTIVATE`; the native fixture
distinguishes that behavior from ordinary automatic initial-delay timing.
Current integration `99f5b640d0deeafe607cd286ca46337d2f1aa18c` is merged at
`aff675a`. Ticket 44 remains **in progress** because actual pin/theme/context
and qualified tooltip-coexistence acceptance remain unexecuted.

Final combined private gates after merging `99f5b640`: **207 passed, 0 failed,
2 intentional ignored probes**. The native tooltip diagnosis was rerun after a
Clippy-only hexadecimal literal correction; strict all-target Clippy, formatting
and whitespace checks pass. Production source is unchanged from `aff675a`; the
remaining tail consists of fixture diagnostics and evidence. The frozen old
actual-run executable remains preserved and is not reused to validate the fixes.

The distinct, **unexecuted** corrected fixture was built from clean
`e3ec1d1a557c3642c22f6273b12341f080b61da6` with the unchanged production
compatibility manifest. It is archived at
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-artifacts/e3ec1d1/ranking_acceptance.exe`,
SHA-256 `A5393C42CA1832E2D9A92ACE264F35BCD081EDF2991BB83A887AE28D9336432D`.
The adjacent `artifact.json` records provenance; build log is
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-e3ec1d1-fixture-build.log`.
No actual result is attributed to this corrected binary.

## Authorized v2 actual step: tooltip edge red remains

The owner-qualified helper and source `9e4652b` fixture ran once after explicit
user/coordinator approval. PID 46804 exited normally with code 0, input elapsed
6.0021741 seconds, total 6.0577255 seconds, child removed and pointer/context
restored. The slot was released and the PID independently confirmed absent.
Actual 144-DPI pin/unpin, Light → Dark Options/save/pixel checks, right-click/menu
cancellation, hover/grace and popup/footer placement passed.

Visual review then found the native tooltip clipped at the screen bottom:
`(2119,1590)–(2539,1642)` exceeds bottom 1600. The raw report's optimistic
`qualified_coexistence` string does not establish complete readable coexistence;
ownership hit checks missed physical screen containment. Its exact origin matches
the unclamped pointer+16/+20 tracking coordinates. Report/screenshots/log/receipt/
hashes and explicit qualification are preserved under
`44-ranking/actual-v2-9e4652b/`. No retry or source change followed. Ticket 44
remains in progress; old failed `17a2dbe` evidence is unchanged.

The subsequent narrow source correction is reviewed at `41fef0ac` against exact
`c17c803f`: both independent reviews PASS0, with 224 passing all-target tests,
two intentional ignored probes and strict Clippy/fmt/diff checks passing. It
measures/clamps the native tooltip to its anchor work area and preserves existing
popup avoidance. [Correction and future-step boundary](44-ranking/tip-edge-fix.md)
records the exact private red/green and unexecuted edge-only v3 helper. No further
live action has occurred; v2's valid checks and raw clipped evidence stay separate.

## Final coordinated v3 acceptance

The subsequent explicitly authorized hover-only v3 ran once from exact frozen
`83ef463` at actual 144 DPI, after hash/fresh-store verification. Root independently
viewed both complete PNGs and accepted tooltip/ranking containment and avoidance.
Input took 2.0678729 seconds; normal Exit0, pointer/context restoration, native
window removal and read-only PID11260-absent confirmation passed. Unmodified raw
records, input hashes, six acceptance mappings and limitations are preserved in
[final acceptance](44-ranking/final-acceptance.md). V2's raw failed tooltip and
valid other checks remain separate. No OS scaling or live collection was tested.
