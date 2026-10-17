# 03 / 11 manual-DPI tooling integration — 2026-10-17

Frozen tooling `7d0da952bd7fbab9cfac9787e04c06187a76155e` merged without
conflicts into exact root `6c2c58b` as
`2b9bac657fdaf6a3e5956b85adbbb0b63497d65d`. The complete merge tree equals
the freeze. This five-file delta changes optional example modules, smoke-script
options and documentation; production, manifest and build policy are unchanged.
The example/modules equal originally reviewed `bbad779e`.

Preserved unchanged and hash-verified reports:

- [Original Spec](03-11-dpi-tooling/dpi-tooling-spec-review.md): 0 findings.
- [Original Standards](03-11-dpi-tooling/dpi-tooling-standards-review.md): P2 for
  synchronous PrintWindow blocking the core taskbar observer/deadline.
- [Standards closure](03-11-dpi-tooling/dpi-tooling-standards-closure-review.md):
  PASS on `7d0da952`; declaration, renderer and all watch-loop calls removed.
- [Final Spec](03-11-dpi-tooling/dpi-tooling-spec-final-review.md): 0 findings;
  actual-DPI predicates and geometry/deadline checks remain intact.

The merger inspected original [all-target results](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-all-tests.log):
**224 passed, 0 failed, 3 intentional ignored**, including the explicitly opt-in
private-desktop preflight. These are the original tooling checks, not a new
full-suite result for the later two-file capture removal. [All-target Clippy](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-all-clippy.log),
[final Clippy](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-final-clippy.log),
formatting and [final pure tests](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-final-pure-tests.log)
are retained externally. The [private green](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-private-green.log)
is isolated current-DPI native evidence; actual_120_to_144_observed remains false.

The final [static receipt](03-11-dpi-tooling/dpi-tooling-bounded-observer-check.json)
records zero parse errors, native declarations compiled, no native methods
called, details rendering absent and geometry observation retained. Its script
SHA-256 `3C296E73C340EC2EFEFA2324464272DF0052A0DEFC92D8FD75B6C061B738DEE7`
matches the frozen smoke script. The merger passed its own source identity,
whitespace and fmt checks; it did not execute that script, compile/freeze
examples, rerun tests or perform any UI/input/scaling/SCM action.

The [prepared procedure](../../../docs/testing/manual-dpi.md) requires the same
visible PMv2 details HWND to show a real stable120→144-DPI sequence, plus
separate identity/time/DPI-qualified owned-window captures outside the observer
thread. Missing/occluded pixels stay unverified. Geometry/native/store results
do not substitute for readable pixels or actual usability. No actual transition,
notification-width acceptance or frozen binary identity is established here.

Tickets 03 / 11 remain in-progress, acceptance boxes unchanged; resolved total
remains **22 / 48**. The separately qualified ticket44 runtime evidence is not
changed by this merge. A later artifact freeze and coordinated manual stage are
separate from this source handoff.
