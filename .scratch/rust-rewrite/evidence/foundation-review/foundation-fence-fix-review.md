# Narrow fence-fix review — 491dd948da541547fe0c1c260bdfb1d19e725ffa

Reviewed only the delta from direct parent `439af8a8777c18717c8641f1af08b855ae127da7`, immutable source, new tests, and preserved red/green/service/controller/Clippy logs. No tests or privileged actions were rerun. The original two-P2 report remains unchanged.

**Status: partial correction; finding 1 remains open for switching back to Automatic.**

The change at `src/service.rs:329-342` correctly retains the maximum pending/current sequence when both refer to the same session, and replaces a prior-session fence with the new session's baseline. The new real-pipe test at `tests/network_protocols.rs:391-431` reaches the previously failing order: another active lease, SelectNetwork(Specific), acknowledgement, initial Request(true), crossing interval, then fresh interval. The archived red log shows Available instead of Starting; the green log confirms this case passes. Repeated requests and session replacement also have direct coverage. The logs record 11 network, 10 service, and four controller tests passing, plus strict Clippy; fmt log is empty.

**Remaining [P2], same network-change contract:** ticket 10:22 requires “网络切换、接口变化和计数器重置后重新建立必要状态”; `docs/testing/process-network.md:11` promises discarding the crossing interval. `src/process_monitor/controller.rs:250-258` still reconnects for every selection change. A new server connection defaults to Automatic (`src/service.rs:167`). Therefore Specific/All → Automatic is represented on the new pipe as Automatic → Automatic, and `src/service.rs:357-363` creates no stronger fence. The initial request at `src/service.rs:334-342` uses only current sequence N. With another lease keeping the sampler alive, crossing sequence N+1 is accepted under Automatic. The new initial-choice test (`tests/network_protocols.rs:435-459`) explicitly accepts that next interval, but does not distinguish initial startup from this real selection-change path; the existing four controller tests do not exercise that distinction.

Preserve/change the selection on the existing lease, or carry explicit epoch-change intent across reconnection. Add a controller-path regression keeping another lease alive, switching Specific/All → Automatic, and rejecting the crossing interval.

Finding 2 (UI-only retention losing intervals) is outside this narrow review and remains open. Real ETW/TUN acceptance remains pending separately.
