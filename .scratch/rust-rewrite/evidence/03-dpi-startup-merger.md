# 03/11 observer startup merge — 2026-10-17

Final reviewed candidate `a9c5bd4d9857dd7883b40195092c11cfdf8f280b`, based on `5b92d58669c74d7f52cf71a6576c4073d0a8cb61`, was merged without conflicts as `67d06c1f7e297bfd53119081ab901845c522203d`. All four candidate files match that immutable source exactly. The preceding ticket 27 observation and qualification remain intact. Production, Rust tests/assertions, examples, manifest, build metadata and Cargo files are unchanged by this merge; the frozen dual-EXE source remains identical to the 5b92 baseline. No artifact was rebuilt or relabeled. The earlier actual DPI attempt retains its separate source `4421e6d4` and BuildID provenance in [the author record](03-dpi-startup-boundary.md); the frozen service validation artifact identity is also unchanged.

The observer now waits for the original process's direct owned `STATIC` child 1002 under the original startup deadline. Only absence is retried; wrong identity, process exit, native read failure/timeout, deadline expiration and the existing independent-DataRoot mismatch remain failures. The private regression extracts and executes the actual observer declarations/function. Author parser/private checks and both independent narrow reviews passed; the merger inspected their immutable source and raw results without rerunning them.

Original independent reports are preserved byte-for-byte:

| Report | Result | SHA256 of canonical original and tracked copy |
| --- | --- | --- |
| [Spec](dpi-startup-spec-review.md) | PASS, zero actionable findings | `BF2781EF153D35B89D4DF989CDD3709A2D523FBE0C2BE3F36683FD35FFAE7B15` |
| [Standards / FFI](dpi-startup-standards-review.md) | PASS, zero actionable findings | `DC8C2DA07CB825E80D7DB1C9B64F25726E95236C60A5DDA504C93EEDB9C0F5C6` |

Canonical originals remain at `E:/RIIR/TrafficMonitor-rs-notes/dpi-startup-{spec,standards}-review.md`. External raw records were read in place, not copied or rewritten:

| External record | SHA256 | Qualification |
| --- | --- | --- |
| [Private final summary](E:/RIIR/TrafficMonitor-rs-notes/dpi-observer-startup-final/summary.json) | `75CB59ED05401BAE0FF73DD2AE7142AEFDD3B17AA998F86342F1325E55764919` | Delayed child ready 737 ms; wrong-owner rejected 30 ms; valid hung target rejected 433 ms, native error 1460, requested read budget 381 ms. Invisible private desktops, no input-desktop switch. |
| [Original GBK live stderr](E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-4421e6d4/observer.stderr.log) | `A08A31B0FBFC09DF5D5D98DA56A31C907A3EC787BD9C07CCE73B752113746BF8` | Only `WM_GETTEXT failed`; live child HWND/native error were not retained. The private child-zero/error-1400 reproduction establishes a failure mode, not the actual live cause. No READY, scaling or pixel acceptance occurred. |
| [Original cleanup state](E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-4421e6d4/state-after.json) | `DB03E5F7E946DFE08DE484133C73036BBE91FEC43377C755FCEB4229344FDB20` | All three owned PIDs and details/taskbar children absent; four legacy hashes/native history/absent Run unchanged. Exact prelaunch geometry was not saved. |

The interrupted details fixture retains exit 1, `manual_end passed=false` and `actual_120_to_144_observed=false`. Desktop ordinary exit/restoration evidence does not turn the interrupted pair into successful DPI acceptance. Tickets 03 and 11 remain in-progress, their unfinished acceptance boxes remain unchanged, and the project remains 23/48 resolved. Actual scaling and notification-width acceptance still require separate coordination by the root agent. Ticket 27's user-notification wait remains specific to idle-frequency acceptance.

Merger checks were source/blob identity, review-copy hashes, external raw inspection and metadata whitespace only. No build, broad suite, private/native execution, product/UI/input/scaling, SCM or quiet-load probe was performed.
