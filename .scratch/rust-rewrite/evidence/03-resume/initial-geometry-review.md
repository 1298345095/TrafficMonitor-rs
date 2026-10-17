# Ticket 03 initial geometry harness review

Reviewed `scripts/smoke-taskbar.ps1` against `0cb6c2b` in the ticket-03 recovery worktree, read-only, on 2026-10-17. The revised diff adds double-sweep capture and retained attempts, refreshes the measured parent rectangle, and preserves the original reserved-right and cleanup assertions.

- The earlier replacement of the cleanup baseline with attached button geometry could accept unintended changes to left/top/bottom. That change and the recomputed reserved-right expectation were removed before this final review.
- PowerShell collection behavior is sound: `List[object].Add` produces no pipeline output, and the ordered dictionaries remain single geometry objects. JSON depth covers these nested scalar snapshots.
- Matching sweeps return to the existing visibility, containment, reservation, and cleanup checks. A stable invalid layout still fails those checks; retained retries do not turn it into a pass.
- The deadline acceptance gap is resolved: line 200 now requires both matching sweeps and `$timer.ElapsedMilliseconds -le 1000` before returning. A late stable sample remains in the observations and cannot pass the capture gate. No remaining concrete correctness finding in the reviewed diff.

No UI, services, display settings, Explorer restart, or product process was exercised. Parser/diff checks were already supplied by the parent; no new tests were added. The previous failed initial geometry record remains a failure with unknown cause. Real DPI and notification-area validation remain outstanding.
