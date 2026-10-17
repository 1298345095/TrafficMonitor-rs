# Manual DPI tooling: narrow final Spec review

Reviewed immutable final freeze `7d0da952bd7fbab9cfac9787e04c06187a76155e` in the ticket-03-recovery repository. Confirmed integrated `6c2c58b` is an ancestor. Compared the previously reviewed tooling `bbad779ef3b4d80da8548f3c609b77e3a51fd03c` with this freeze for the example/modules, smoke script and manual-DPI document: exactly two files, +2/-24; the example/modules are unchanged.

**No actionable Spec findings. The narrow correction preserves the real-DPI acceptance predicates and does not claim actual acceptance.**

The smoke script removes the `PrintWindow` import, `PrintOwn`, details capture helper and on-DPI-change synchronous capture from the core observation loop. It retains pinned process lifetime/image and initial HWND checks, actual PMv2/visibility/DPI/geometry observations, 250 ms details sampling, the bounded watch, and existing taskbar recovery/layout deadlines (`smoke-taskbar.ps1:226–234,350–367,465–479`). No production or global DPI-policy change is introduced.

The unchanged details predicate still requires one visible PMv2 HWND, an actual stable120-DPI baseline and15 seconds at144 DPI; manual deadlines, native minimum/font/scroll and save/recreate/sort checks remain unchanged. This continues to prepare ticket11:20's “对窗口最小尺寸和 DPI 变化作实际验证” and ticket03:29's usable, unclipped scaling requirement without substituting geometry for readable pixels.

`manual-dpi.md:9,48` now explicitly separates stable120/144 visible owned-window captures from the observer's sampling thread. Captures must retain time, actual HWND DPI and identity; occlusion invalidates visual evidence and missing captures leave acceptance pending. It also requires reading actual initial DPI rather than assuming historical150%. `result=passed` alone still does not prove a transition, readable pixels or physical usability.

This is source/document closure only. Previous private144-DPI evidence remains labeled `actual_120_to_144_observed=false`; no new real transition or screenshots were reviewed or inferred. No builds, script/native calls, UI/input, SCM or scaling actions were performed.
