# 11: Realtime process details verification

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
  [formatter check](11-process-details/unpolled-fmt.log) passed.

The service query/action functions are injected private fixture functions; all would fail the test
if a real service action were attempted. No actual UI, ETW, SCM mutation or user-data import was run
for this correction. Ticket 12 will accumulate ranking/EMA at the same accepted-update seam.

## Scope and remaining acceptance

The branch converged through ancestry merges with controller/recovery freeze `0eb2f09`, login
`90b1852` and selection/import follow-up `3c65e11`, and the current integration branch. Merge resolutions
preserve GPU monitoring, the network-attribution system module, one details refresh method, and the
same shutdown flag shared by the controller owner/worker. Network selection now follows explicit combo
changes and actual base-monitor selection transitions, including applied imports.

[Final formatter check](11-process-details/freeze-fmt.log), [unrestricted strict Clippy](11-process-details/freeze-clippy.log)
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
