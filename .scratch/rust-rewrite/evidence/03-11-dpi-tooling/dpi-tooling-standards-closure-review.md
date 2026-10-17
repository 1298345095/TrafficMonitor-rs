# DPI tooling P2 closure review

Reviewed candidate: `7d0da952bd7fbab9cfac9787e04c06187a76155e`.

Direct parent: `6c2249603282e809833add4489484e3b77ac9eb2`.

**PASS — the preserved P2 is resolved.** The exact fix changes only `scripts/smoke-taskbar.ps1` and `docs/testing/manual-dpi.md` (+2/−24). It removes the native `PrintWindow` declaration, `PrintOwn`, details screenshot helper and every watch-loop call to that renderer. No substitute blocking capture operation is introduced.

The observer retains its pinned details process/image/start-time and original-HWND checks, the 250 ms metadata observation schedule, one-second existing-taskbar geometry limits, bounded recovery watch, current-generation reservation verification, normal exit/child-removal checks, handle disposal and caller DPI-context restoration. The fix therefore removes the added target-rendering dependency from the core observer without weakening those checks.

Documentation now requires separately coordinated visible captures at stable 120/144 DPI outside the observer thread, with capture time, actual HWND DPI and identity. Occlusion invalidates pixel evidence; missing captures keep visual acceptance pending. It does not infer readable pixels or physical usability from native geometry alone.

No new actionable finding in this narrow correction. The original [Standards report](E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-standards-review.md) remains unchanged. This closes its synchronous-details-capture P2 only and does not certify an actual OS DPI transition.

Read-only immutable source review; no builds, tests, native execution, UI/input, SCM or scaling actions performed.
