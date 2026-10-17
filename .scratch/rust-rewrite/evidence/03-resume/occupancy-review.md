# 03 actual occupancy evidence audit

Read-only audit of `03-notification-occupancy.json`, its `occupants-steady.png`, and `scripts/smoke-taskbar.ps1`. The script matches commit `593b215442f114cb48f9c9d39021be5276b61aa0` (blob `ab94a5b8c44462f76065422059155b7931b25ed1`). Independently hashing the archived EXE reproduces `AE51072D2FE9CEA4B7FC5EC7FAF2957226DB543AE0899FB83B07CCF666883FDF`.

**Actual taskbar-button occupancy visibility: passed for this run.** The fixture creates twelve minimized, distinct-AppUserModelID windows and three notification icons, then disposes them. Creation/removal events occur at 1,333 / 13,066 ms (11,733 ms active). The steady screenshot visibly contains twelve fixture taskbar entries and complete upload, download, CPU, and memory text. Before/during/after occupancy layouts retain exactly adjacent button/view bounds: button right = view left = 1,907; view right = parent right = 2,193. Their DPI remains 144 (150%).

**Actual notification-area width change: not exercised.** All three recorded `TrayNotifyWnd` rectangles remain x=2,193..2,560, width 367; the parent right boundary also remains 2,193. Merely registering three icons does not prove a visible notification-area expansion. The screenshot shows no three added information icons in the visible notification area; overflow is a plausible explanation, not a measured fact. The unchanged width cannot support notification-width adaptation acceptance.

PID 21008 exits normally with code 0, removes its child, restores the task-button right edge to 2,193, and records successful detach/normal exit. Menu and double-click message checks pass later in the same run, after occupants are removed; physical mouse interaction and operation while occupied are not separately demonstrated.

The evidence supports the narrow occupancy/visibility claim. Keep 03 **in-progress** for deferred manual DPI and actual notification-width validation. This audit performed no new source changes or runtime/desktop actions and does not alter the separate foundation Standards report.
