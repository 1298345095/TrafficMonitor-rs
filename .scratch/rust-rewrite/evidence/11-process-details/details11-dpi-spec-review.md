# Ticket 11 DPI: independent Spec review

Reviewed immutable `da489c8f1d6ec297dbc59cdcef7f8a684231eb3d` against base `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`. Exact three-dot delta changes only `src/process_details_window.rs` and `tests/process_details_dpi.rs`. No builds, test executions, UI/input, service or scaling actions were performed.

**Actionable findings: none. Missing narrow-scope requirements or scope creep: none identified.**

Ticket 11:20 requires “保存排序和窗口大小，恢复后列与内容仍可操作；对窗口最小尺寸和 DPI 变化作实际验证”. Production creation now enters a scoped PMv2 context before creating the top-level HWND and every child (`process_details_window.rs:66–88,117–258`). Saved outer-window DIPs are scaled once using the created details HWND's actual DPI, rather than its unaware owner's 96 DPI. The unchanged default manifest declares no global DPI policy; this is a per-window correction.

The RAII guard restores the caller on success and early returns. Public show/refresh/message navigation and internal font, geometry and save operations acquire the same temporary scope (`261–289,343–398,465–525`). Minimum tracking size remains 640×360 DIPs; fonts, columns and child geometry use the details window's actual DPI. `WM_DPICHANGED` applies the physical suggested rectangle then refreshes fonts/layout (`620–640`). Save converts physical outer size back to DIPs while excluding minimized/maximized bounds. Sorting, collection ownership, retained activity and source data are outside the production delta. This follows spec:53's Win32 resource encapsulation requirement.

Inspected private test source and preserved logs. The original source produced awareness 0 / DPI96; the corrected production constructor produces PMv2 details/children at144 DPI from an unaware owner at96, restoring the caller. The fixture checks 900×520-DIP restoration, 640×360-DIP minimum/save/reopen, all child physical bounds, 21-pixel fonts and scaled columns. Existing focused/controller logs report 11+11 passes; no reviewer rerun occurred.

Evidence remains appropriately limited: private native creation at current monitor DPI does not prove an actual user OS/monitor DPI transition. The original ticket's deferred live transition/acceptance boxes and in-progress status remain open; this is not a source defect or an acceptance pass.
