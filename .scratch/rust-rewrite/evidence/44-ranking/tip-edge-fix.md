# Native tooltip edge correction and narrow live acceptance

Immutable reviewed source is `41fef0ac0caad6e3b711151aa39bf918e75d03d7`,
including exact integration `c17c803f1801dd3476d6becd46ad74757d751a68`.
Production correction is `664a3c4`; prepared capture correction is `f8ced73`.
Independent Spec and Standards reviews both pass with zero findings. Their
unaltered reports are retained beside this note. The final convergence run has
**224 passed, 0 failed, 2 intentional ignored probes**, with strict all-target
Clippy, formatting and whitespace checks passing. No actual input followed v2.

The actual v2 raw report/crop and explicit qualification remain unchanged in
`actual-v2-9e4652b/` and the canonical independent store. The old `17a2dbe`
failure is separate. Valid v2 actual pin/unpin, Light → Dark/save, context menu,
hover and popup/footer placement evidence remains applicable; those production
paths did not change in this correction.

## Source and regression boundary

The existing `NativeTip` resource adapter now occupies its own production file.
Its create/observe/hide inputs, 500-ms timing, text bound, native flags, owning
parent and destruction lifetime are retained. No collector, generic interface or
test hook was introduced. The observer still supplies sampled physical POINT and
owned anchor inside its existing PMv2 scope.

The adapter reads the anchor monitor's work area, updates retained native text,
uses the measured prior size for initial tracking position, activates the tool,
then measures and clamps again for first activation or changed text. Stable
observations do not jump back to an unclamped pointer offset. Native errors
propagate through the existing observation result. Existing popup avoidance sees
the corrected native rectangle afterward and can move the ranking popup aside.

Recorded point `(2103,1570)`, extent 420×52 and work bottom1540 now produce a
bottom of1536, replacing the old1642. Public geometry and exact production-native
adapter tests were red first. The native test reproduced bottom1642 on a private
invisible desktop, then passed containment, stable repeat placement, a larger
changed-text extent, retained text after the caller string was dropped,
hide/destruction and caller DPI-context restoration. The public test also checks
that ranking placement remains disjoint from the now-raised native tooltip.
Logs: `tip-edge-red.log`, `tip-geometry-red.log`, `tip-edge-green.log`,
`clamp-all-tests.log`, `clamp-clippy.log`.

## Prepared step at the reviewed-source checkpoint

`ticket44-edge-v3.ps1` / `ticket44-native-v3.cs` narrow the next coordinated step
to the fixed bottom-edge tooltip, ranking coexistence/placement and cleanup.
They do not click, open Options or repeat pin/theme/context checks. Maximum
physical input time is **30 seconds**; typical work is one pointer hover and two
captures. The independent future store is
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-v3-edge-store`.

Before copying pixels, both windows must be fully within the anchor work area
and their physical monitor, have disjoint bounds, and pass owner/visibility plus
five owned interior-point checks. Private preflight explicitly rejects v2's
recorded off-screen rectangle; it confirms tool identity, exact selector,
visibility/hit testing, native destruction and private-desktop restoration/close.
Its log is `v3-private-preflight.log`. The capture helper never invokes remote
memory, external focus/topmost overrides or system DPI changes.

The original pointer and helper-thread DPI context restore before normal Exit
40002 and its bounded wait. Any obstruction/failure aborts without automatic
retry. A fresh frozen artifact/receipt will name exact source and SHA-256 values
after this reviewed-source checkpoint; **new explicit user availability/desktop
coordination is required** before running it. Ticket 44 remains in progress.

## Dedicated integration merge — 2026-10-17

Final `83ef46316c4ae0f53d8fc9aca0afe983fff7bde2` merged without conflicts as
`f5df7237c317a276cf9c9589f5183689825535bb`, retaining exact root `c17c803f`.
The complete merge tree equals the handoff, and production/examples/tests/build
files equal independently reviewed `41fef0ac`. Both zero-finding original
review copies were hash-compared with their external counterparts.

The merger inspected the final all-target log (**224 passed, 0 failed,
2 existing intentional ignored**, 61 target summaries), strict Clippy and
retained private red/green records. Its own source whitespace, source/tree
identity and `cargo fmt --all -- --check` passed. No duplicate suite or live
UI/input, SCM, UAC, ETW or package operation was performed here.

V2 raw evidence and its [explicit qualification](actual-v2-9e4652b/qualification.md)
remain unchanged; evidence tree `2cfbd1af59d38f821ea7136842039cc832473797`.
The report's optimistic `qualified_coexistence` string is not accepted: its
tooltip bottom1642 exceeded physical screen bottom1600. Valid pin/unpin,
Light→Dark/save, context menu and popup/footer observations stay recorded.
Neither the old `17a2dbe` attempt nor this clipped v2 attempt is relabeled as
corrected-source live edge acceptance. A separately identified future fixture
and its coordinated actual edge step remain pending; no result is attributed
to an unexecuted artifact. Ticket44 remains in-progress, boxes unchanged,
resolved total 22 / 48.

## Subsequent actual edge acceptance — 2026-10-17

After new explicit user consent, exact source `83ef463` and the frozen v3 helper
ran once on the current desktop. Actual 144-DPI tooltip bottom1536 fits work-area
bottom1540, popup moved aside, and both complete captures passed physical monitor
containment before copying pixels. Root independently viewed the two PNGs and
accepted the fully readable result. Input took 2.0678729 seconds; normal Exit0,
pointer/context restoration and PID11260 removal were confirmed. No clicks or
other runtime action occurred. See [final acceptance](final-acceptance.md) for
the exact artifact identities and six-criterion mapping. Earlier prepared/pending
statements above describe their historical checkpoints; v2 raw evidence remains
unchanged. Ticket44 is now resolved; total23/48, with no OS DPI transition claimed.
