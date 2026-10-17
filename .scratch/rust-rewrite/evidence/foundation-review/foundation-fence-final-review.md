# Final narrow fence review — 5d04a21259d70ba094dff14ea01ffe0918143c07

Reviewed the immutable delta from parent `491dd948da541547fe0c1c260bdfb1d19e725ffa`, production framing/controller code, added tests, and archived red/green evidence. The original two-P2 review and first partial-fix review are preserved unchanged.

**Status: original finding 1, including Specific/All → Automatic, is resolved by source and targeted regression evidence. No new blocking defect established in this delta.**

Ticket 10:22 requires “网络切换、接口变化和计数器重置后重新建立必要状态”; the documented contract discards the crossing interval. `src/process_monitor/controller.rs:254-262` now clears visible rates without dropping the established pipe/lease or resetting its accepted cursor. The worker waits until its outstanding status/snapshot reply is drained before sending the new selection (`:403-425`, `:524-542`). Replies belonging to an older acknowledged epoch never reach Publisher. Rapid subsequent choices remain pending until the latest choice is acknowledged, so status and JSON snapshot framing remain ordered.

Desired/sent/acknowledged/completed epochs distinguish initial Automatic from an actual return to Automatic. Reconnect carries boundary intent until a fresh Available interval is accepted (`:367-378`, `:452-455`). Command 4 byte 6 explicitly requests the fence, including for a replacement connection already defaulting to Automatic (`src/service.rs:358-363`, `:493-516`). The earlier same-session maximum fence remains intact. Existing zero-flag selection frames stay accepted; the parser permits only the new 0/1 flag, retains the reserved-byte and selection-payload checks, and remains fail-closed for invalid framing. Both ends of this new flag require the updated internal protocol implementation.

Selection acknowledgement and old-response draining retain the existing two-second deadlines; failure clears rates and uses the existing retry budget. Shutdown and ownership paths are unchanged.

The real-pipe/controller regressions cover Specific and All returning to Automatic while a keeper lease stays active, immediate rate clearing with a paused server, old/crossing intervals absent from publications, reconnect before first fresh data, and unchanged initial Automatic without an extra delay. The archived baseline red and reconnect-intent-disabled experiment each fail the relevant crossing assertion; final logs record seven controller, 11 network and 10 service tests passing, plus strict Clippy/fmt. These records were inspected, not rerun.

No source/git changes or builds/tests/UI/SCM/ETW/registry/network/DPI actions were performed. This closes the source finding, not the separately pending real ETW/TUN acceptance.
