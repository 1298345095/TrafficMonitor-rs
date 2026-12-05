# 11: Realtime process details verification

2026-10-23最终状态：原六AC已由既有模型 / controller / 原生UI证据和[v2实际DPI及像素](03-11-dpi-1216818c-v2-final.md)覆盖，经[独立闭票审计](11-13-37-closure-audit.md)及merger raw核对后resolved。以下各阶段pending/held叙述为其当时历史，不覆盖失败原件；本票Answer给出逐项最终映射。03通知区专项和48整体仍未完成。

Implementation: `d2b8648` (desktop collection controller and retained activity),
`f495601` (native details table and fixture), with follow-up evidence/checks in this ticket branch.

## Behavior and ownership

- The desktop owns one asynchronous `ProcessMonitorController`. Its cloneable handle provides
  immutable snapshots, explicit collection requests, service actions and refresh. The service panel,
  details and ranking consume this source. Closing a consumer cannot drop the desktop's pipe lease.
- The retained activity model consumes snapshots whether the details window is visible or hidden.
  It deduplicates a session/sequence, keys confirmed lifetimes by PID plus creation FILETIME, keeps
  acquired names, and distinguishes unavailable rates from a valid interval with zero traffic.
- Incomplete identities are explicitly current-interval observations. They are removed on the next
  interval or unavailable transition. Their bytes never transfer to a later confirmed lifetime;
  protected PIDs are not presented as proven lifecycle identities or retained once per second.
- Same-name groups sum the confirmed child rows exactly once. Expansion adds child display rows;
  those display rows are not fed back into accumulation. Seven sortable columns, virtual row
  callbacks, horizontal/vertical scroll and persisted sort/window dimensions are implemented.
- The native window saves preferences in independent `process-details.json`. Startup reads errors
  into visible status. Minimum size is 640×360 DIPs, and DPI handling scales control geometry,
  fonts and columns. Collection enable/stop buttons route through desktop lifecycle commands.

## Executed checks

- [Initial red](11-process-details/model-red.log): the public retained model import did not exist.
- [Model and private native fixture](11-process-details/native-green.log): confirmed PID reuse,
  duplicate snapshot suppression, bounded incomplete identities over 999 intervals, same-name
  expansion and totals, acquired short-lived names, and exit/idle zero-rate semantics passed.
  The native private-desktop fixture exercises 5,000 rows, sorting, expansion, scrolling, retained
  scroll position, close/reopen while new activity is accumulated, size/sort restoration and minimum
  geometry. Twenty native redraws finished within the two-second response bound.
- [Controller real-pipe tests](11-process-details/controller-green.log): view handle close and refresh
  keep the lease; cancelled management recovers after refresh; a deliberate pending pipe response
  does not delay immutable snapshot reads or desktop-owner shutdown. These tests use a private named
  pipe and injected service query/action functions; they do not start ETW or modify SCM.
- Actual visible fixture PID 10892: launched from an ordinary parent without elevation, used only
  synthetic rows and a temporary preferences directory, and exited normally. Owned-PID enumeration
  and `PrintWindow` captured [expanded 1050×620](11-process-details/expanded.png),
  [minimum 640×360](11-process-details/minimum.png), [both scroll directions](11-process-details/scrolled.png),
  and [reopen with retained activity](11-process-details/reopened.png). The parent independently
  inspected the expanded screenshot. [Actual report](11-process-details/actual-report.json).
  The title explicitly labels synthetic data. No actual user data was imported or altered.

## Independent review correction: unpolled desktop intervals

The independent spec review found a confirmed P2 in source `439af8a`: synchronous host-settings
import can keep the desktop message loop busy across multiple intervals. The controller received
a confirmed short-lived process in one interval, then an empty interval, but the desktop fed only
the latest transport snapshot into its retained model. The earlier window-hidden fixture did not
cover a paused message loop, so it did not prove retention under this condition.

Source fix `12cf8d307d22cf9894ce80a2361cfe8b347efbac` moves retained activity ownership into the
controller publisher. It consumes every accepted snapshot before replacing the latest view.
The immutable view exposes that retained state; the desktop takes a cheap clone instead of
accumulating only its last observed raw snapshot. Copy-on-write state changes and retained-map
copies run on the worker before taking the short UI view mutex. This introduces no per-interval
raw snapshot queue or persistent process-history facility. Storage remains one record per confirmed
lifetime plus current-interval incomplete identities, rather than one record per observed interval.
Request/unavailable transitions invalidate rates without discarding confirmed totals. Existing
worker sequence and retired-session fences remain upstream and unchanged.

- [Real-pipe red](11-process-details/unpolled-red.log): latest-only reconstruction at the public
  snapshot boundary produced zero rows after the A → empty transition; the test expected A.
- [Real-pipe green](11-process-details/unpolled-green.log): the same public handle test resumes
  consumption only after both intervals arrived and sees A with 4,096 bytes exactly once and zero
  idle rate. It also checks confirmed PID reuse, bounded current-only incomplete identities,
  immutable held views, unavailable rates, refresh without repeated totals, a new session and
  rejection of a retired session's replay.
- [Controller regressions](11-process-details/unpolled-controller.log): all five real-pipe controller
  tests passed. [Retained model tests](11-process-details/unpolled-model.log): all three passed.
- [Unrestricted all-target strict Clippy](11-process-details/unpolled-clippy.log) and
  [formatter check](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/11-process-details/unpolled-fmt.log) passed.

The service query/action functions are injected private fixture functions; all would fail the test
if a real service action were attempted. No actual UI, ETW, SCM mutation or user-data import was run
for this correction. Ticket 12 will accumulate ranking/EMA at the same accepted-update seam.

## Scope and remaining acceptance

The branch converged through ancestry merges with controller/recovery freeze `0eb2f09`, login
`90b1852` and selection/import follow-up `3c65e11`, and the current integration branch. Merge resolutions
preserve GPU monitoring, the network-attribution system module, one details refresh method, and the
same shutdown flag shared by the controller owner/worker. Network selection now follows explicit combo
changes and actual base-monitor selection transitions, including applied imports.

[Final formatter check](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/11-process-details/freeze-fmt.log), [unrestricted strict Clippy](11-process-details/freeze-clippy.log)
and [affected details/desktop/login tests](11-process-details/freeze-focused.log) passed on the
`3c65e11` convergence. The subsequent latest-root merge introduced ticket 24's floating-window/import
adjacencies. To use one shared resolution, this branch merged `17b601b3` from the login owner and took
that exact desktop source; `git diff 17b601b3 HEAD -- src tests` was empty after merging. The login
owner's all-target compile check passed on that resolution. This branch also contains root history
fixture fix `e7641b5` and latest integration `593b2154`. The final combined review/gate remains with
the root integration owner; no duplicate whole-suite retry was run solely for the fixed sleep.

An unrestricted strict-Clippy run passed before the final selection/import merge; the log is
[preserved](11-process-details/strict-clippy-before-selection-sync.log). A complete test run on that
convergence passed the controller, desktop lifecycle and preceding suites, then encountered the known
live-history fixture's fixed 2.3-second timing assumption. The [failure](11-process-details/pre-convergence-history-failure.log)
and [one focused rerun passing without production changes](11-process-details/history-focused-rerun.log)
are retained. The root integration owner is addressing that fixture and will run the final combined
review/gate. This failed full run is not presented as a complete-suite pass.

This is UI/model evidence, not a new actual-service traffic acceptance. Ticket 09's real TCP evidence
remains its own source. No service installation/start, UAC, ETW start, system DPI change, process action
or connection-details implementation was performed for this fixture.

The private fixture sends the DPI-change message at 96 DPI and verifies resulting geometry. An actual
system/monitor DPI transition remains user-deferred; it is not claimed as verified. Persistent process
history and service recovery/login behavior belong to their own tickets. The retained activity here
lasts for this desktop run and is independent of details visibility.

## DPI preflight correction — production creation context

Preflight on integration `a8444cdd` found a concrete gap in the earlier DPI
evidence: the global manifest remains unaware, and details creation inherited
the calling thread's context. A manually sent WM_DPICHANGED did not prove that
Windows would naturally deliver that message to the production HWND.

Public native red: on a private **non-input** desktop, explicitly set the caller
and ordinary owner HWND to DPI-unaware, then call unchanged production
`ProcessDetailsWindow::create`. The actual details HWND reported awareness **0**,
DPI **96**; list 2800, status 2801 and buttons 2802/2803 all reported awareness 0,
DPI 96. Caller restoration was true. The test expected the actual target to be
PMv2 and failed. [Original red log](11-process-details/ticket11-dpi-red.log).
No helper-level PMv2 creation bootstrap or actual system DPI action was used.

Fix source **`da489c8f1d6ec297dbc59cdcef7f8a684231eb3d`**, after a clean
fast-forward of the active ticket 11 branch from af63bd0 to a8444cdd:

- A private RAII guard scopes production creation/children and view
  show/refresh/dialog calls to PMv2 and restores the prior caller context.
  Geometry, font/layout and save paths also retain that coordinate context.
- After creating the HWND, restored outer dimensions use the **details HWND's
  own actual DPI**, rather than an unaware owner's 96. Saved DIPs are applied
  once. The global manifest is unchanged; other top-level UI contexts remain
  deliberate and independent.
- The existing settings file stays unchanged in format/units: the original
  save path stored logical dimensions by dividing bounds by the HWND's DPI.
  The corrected PMv2 path divides physical bounds by actual DPI, retaining those
  same DIPs. No user-data migration or collector/model behavior was introduced.

The same public regression passed with an unaware owner still at 96 and actual
production details/each child at exact **PMv2**, reported **144 DPI**. Caller
awareness was restored after create, show, refresh and dialog navigation. Native
physical metadata checks on that private desktop additionally verified:

- Saved 900×520 DIPs restore as 1350×780 physical pixels, not the owner's size.
- The actual WM_GETMINMAXINFO minimum is 960×540 physical pixels for 640×360 DIPs.
  At that minimum the client is 938×484; list bounds are (18,156)–(920,466),
  retaining an 18-pixel bottom margin. Status is (18,18)–(920,96); buttons are
  (18,102)–(234,144) and (252,102)–(468,144), inside the client and nonoverlapping.
- Every control's native font has height -21; first list column width is 375.
  Status height scales to 78, and the list retains over 500×150 logical pixels.
- Public refresh from the unaware caller does not shrink/misplace controls.
  Save/recreate preserves 640×360 DIPs and reproduces the same physical layout.
- The existing 5,000-row sort/expansion/scroll/close/reopen fixture passed
  **unchanged**, retaining prior sort/store and collector ownership semantics.

[Geometry/context green](11-process-details/ticket11-dpi-geometry-green.log)
and [final focused log](11-process-details/ticket11-dpi-focused.log) retain native
metadata. Final checks on da489c8: **11 focused UI/model/desktop tests + 11
controller tests passed**, formatter and strict unrestricted all-target Clippy
passed. The first focused command used two nonexistent target names and stopped
before running tests; its CLI error was corrected before the final focused run.
It is not presented as a product failure or a pass. Build target stayed at
`E:/RIIR/TrafficMonitor-rs-notes/build-ticket11`, jobs=2, SDK rc PATH process-only.

This correction has **no ordinary desktop, current input, service/SCM mutation,
actual user store or OS DPI transition observation**. Preferences used only a
private temporary fixture directory. Earlier screenshots remain preserved as
their original synthetic-window evidence; they are not retroactively relabeled
as PMv2/real-transition proof. Actual user-coordinated monitor/system DPI
transition and final acceptance remain pending under ticket 11. Independent
review/convergence is recorded below; Progress stays in-progress.

Exact private test EXE/PDB and source archive for da489c8 are retained outside the
managed worktree at `E:/RIIR/TrafficMonitor-rs-notes/ticket11-dpi/`;
[`dpi-artifacts.json`](11-process-details/dpi-artifacts.json) records their hashes.
This is the private test artifact, not a launched ordinary desktop application.

### Independent review and latest integration

Both [Spec](11-process-details/details11-dpi-spec-review.md) and
[Standards](11-process-details/details11-dpi-standards-review.md) independently
passed exact da489c8 with zero actionable findings. Their original reports are
preserved, including their explicit limitation that private PMv2 checks do not
constitute a real user DPI-transition acceptance.

Current integration `222f13d725c2a7daf6f4b98f7a280732962620c9` was merged into
the active ticket 11 branch without conflicts in
**`d0792640ae36e4fce4ac1f46e7858541238aaac9`**. The reviewed production details
file and its new native regression remain byte-identical to da489c8; a scoped
`git diff --quiet` equality check passed. The incoming changes add opt-in network
attribution provenance to shared process snapshots/service serialization. The
details correction introduced no additional integration changes.

On exact d079264, formatter, strict all-target Clippy, **37 focused/shared tests**
(details model, both native window tests, desktop lifecycle, process monitoring,
network protocol and service-pipe contracts) and **11 controller tests** passed.
The unchanged production DPI regression still reports private HWND/children PMv2
at144, an unaware owner at96, restored caller and the physical geometry above.
Convergence logs are named `ticket11-dpi-converged-*` in this directory. No
ordinary GUI/scaling acceptance was run or requested for this convergence.

Exact converged source ZIP/private native test EXE/PDB are retained at
`E:/RIIR/TrafficMonitor-rs-notes/ticket11-dpi/converged-d079264/`, with hashes in
[`dpi-converged-artifacts.json`](11-process-details/dpi-converged-artifacts.json).
The subsequent handoff commit changes evidence/issue commentary only. Acceptance
example/tooling edits remain on the package agent's isolated branch; this branch
does not edit them. Actual user-coordinated OS/monitor scaling remains pending,
and no ticket acceptance checkbox or resolved status was added.

### Final recovery-root refresh

Before final handoff, released root
`2c8264486b138bb24355819c494aa4fb1243f78d` was merged without conflicts in
**`a57e04322e467dfaf05747753fb3b01cf4e29956`**. The incoming source changes are
limited to ETW ownership and service runtime; the reviewed details production
file and native DPI regression again have an empty diff against da489c8.
Both native details regressions passed, including the same unaware-owner PMv2
creation/geometry proof and unchanged sort/scroll/reopen fixture. Three targeted
`service::runtime` unit checks passed, and the diff check was clean. These are
the justified final shared checks; no duplicate broad suite or desktop/scaling
run was performed. The coordinator will run the final combined suite after all
source and acceptance-harness changes converge.

The logs are `ticket11-dpi-root2c-native.log` and
`ticket11-dpi-root2c-runtime.log`. Exact converged source is retained outside the
worktree at `E:/RIIR/TrafficMonitor-rs-notes/ticket11-dpi/source-a57e043.zip`.
The final evidence-only commit does not change production/tests. All actual user
OS/monitor DPI-transition acceptance remains pending.

### Dedicated integration merge — 2026-10-17

Final `4b0619cd29ceafa911e8351afb67928933e59a03` merged without conflicts as
`38d19cf1648af82e9898af228fa0d22a505c2b8d`, preserving exact released root
`2c826448` and its recovery preparation. The full merge tree equals the handoff;
production `process_details_window.rs` and `tests/process_details_dpi.rs` equal
reviewed `da489c8`. Both zero-finding review copies match their external hashes.

The merger inspected the 37 focused/shared plus 11 controller convergence
results and strict Clippy/fmt, then the final two native details and three
runtime passes after `2c826448`. Its own source whitespace, source/tree identity
and `cargo fmt --all -- --check` passed. No duplicate suite, live window/input,
SCM, ETW, UAC, scaling or package operation was performed here.

The unaware-owner red and production PMv2/current-144-DPI private green remain
their original isolated evidence. Actual user OS/monitor DPI-transition
acceptance is still pending; ticket11 stays in-progress, acceptance boxes stay
unchanged and resolved total stays 22 / 48.
