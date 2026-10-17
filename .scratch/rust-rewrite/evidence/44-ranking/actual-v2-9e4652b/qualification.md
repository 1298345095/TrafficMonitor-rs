# Actual v2 result qualification

The original report/log/screenshots are preserved unchanged. The report's
`qualified_coexistence` string is **too strong**: owned-HWND hit checks did not
prove physical-screen containment.

One explicitly authorized run used clean source `9e4652b`, EXE SHA-256
`7A8E60BBDDE830513E74F1B9883FB72D5C3F8F81B717F1765A53C01681133932`,
helper `CC907E87…`, native helper `DDCF0372…`, fresh independent
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-v2-live-store`, PID **46804**.
At actual **144 DPI**, input took **6.0021741 seconds**, total **6.0577255**.
Normal exit **0**, removed transparent child and pointer restoration are recorded;
a read-only check confirmed PID 46804 absent. Held buttons and helper-thread DPI
context were restored before the exit wait. The slot was released; no retry ran.

Valid checks:

- Hover delay, popup traversal and leave grace; transparent area with CPU/memory
  rows only, width 180 physical pixels for 120 logical pixels.
- Native tooltip PID/owner/visibility selection, disjoint tooltip/popup rectangles
  and five owned hit-test points at both capture targets.
- Area click pins across pointer leave; second click unpins/hides.
- Normal Options applies/saves Light → Dark. Owned popup background RGB captures
  are `0xF9F9F9` then `0x202020`.
- Popup stays on its anchor monitor; popup and four footer HWND rectangles fit
  physical work area `(0,0)–(2560,1540)` for floating/taskbar/dark observations.
- Right-click dismisses popup and enters owned native menu mode; cancel succeeds.

**New actual red:** native tooltip rectangle
`(2119,1590)–(2539,1642)` exceeds physical screen bottom 1600.
`native-tooltip.png` shows only its top strip; its off-screen portion is black.
This is not a fully readable on-screen tooltip and does not establish accepted
full-tooltip coexistence. `WindowFromPoint` can identify a native window at an
off-screen point, so the helper's hit checks alone were insufficient.

Its origin exactly matches the implementation's pointer offset: area center
`(2103,1570)` plus `(16,20)` gives `(2119,1590)`. `NativeTip::observe` uses
`TTF_ABSOLUTE` / `TTM_TRACKPOSITION` without work-area clamping. This is separate
from the old attempt's lookup ambiguity. No source correction or further input
has occurred. Ticket 44 remains **in progress** for tooltip edge placement and
qualified acceptance. No actual system scaling, live ETW/positive Top-5,
SCM/UAC, Run/login, Explorer or network configuration change was performed.
