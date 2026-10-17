# Ticket 44 narrow Spec P2 closure

Reviewed immutable `aff675a641f7b9aba90d199044584dc95bb740fe`, specifically fix `04116b6f947e640221777958ea518462e8dc28bf`, against original reviewed `17a2dbe7e41cb4bebc4fb13806b14e9e7f3a6676`. Known recovery integration and the independent font fix are outside this narrow judgment. Original report is preserved.

**Original size P2: resolved in source. No remaining concrete counterexample for that finding.** Ticket 44:23 requires “固定宽度、长名称、系统深浅主题和跨 DPI 布局保持可读”.

`ranking_interactions.rs:49–54` now computes a uniform layout density from both physical work-area dimensions and actual-DPI margins, retaining actual density whenever the full layout fits. `process_ranking_window.rs:412–498` applies that density to the popup, font and all four footer controls; painting/icons use the same stored density. Placement bounds the size as well as origin (`ranking_interactions.rs:59–64,90–100,153–158`). Actual monitor DPI remains separate for the 32-pixel approach zone and tooltip margins. Both anchored show (`process_ranking_window.rs:288–310`) and DPI messages (`804–809`) use production layout/placement.

The original 1920×1040 work area at 192 DPI now yields density 158, a 1069×1020 popup, and reachable footer bounds. This directly closes the previous bottom=1248 overflow without merely clipping its buttons. Inspected preserved red/green logs: the exact pure regression fails before the fix with bottom=1248; afterwards it and all existing placement tests pass. The native private-desktop test uses a synthetic oversized DPI message from an unaware caller and verifies physical popup bounds plus every footer control (`tests/process_ranking_window.rs:220–240`). No tests were rerun by this reviewer.

Final evidence-only `e3ec1d1a557c3642c22f6273b12341f080b61da6` has no production-source/manifest/build delta from the reviewed candidate. Its reported 207 private passes do not establish live interaction acceptance. The retained actual `17a2dbe` tooltip-coexistence failure and unexecuted pin/theme/context steps remain open; no actual desktop or OS DPI acceptance is claimed.
