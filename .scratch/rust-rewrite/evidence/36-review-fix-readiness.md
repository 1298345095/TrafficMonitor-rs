# 36：独立审查后的三项修正（2026-10-25）

以不可变候选 `62f263b340b65877a068586c51cf8eca98dc19fe` 为父提交，针对 Spec 的三个 P2 和 Standards 的重复 DPI P2 做窄修正。原候选、原始像素失败、双审报告及原证据保持不变；本记录不勾选物理验收，也不替代根组合门禁。

1. **纵向数值最小宽度。** 当前所选字体实际测得的完整数值必须能放入扣除既有 padding / offset 后的单行宽度；标签和值分两行不能绕过该条件。不足时明确返回 `vertical taskbar thickness cannot fit the selected numeric value`，新附着在外部矩形写入前失败，保留用户字体/内容选择。实时内容变得过宽时隐藏 owned view / ranking，保持原保留区和活 witness，允许继续重试或 guarded detach，避免默默展示截断数字。两个私有桌面用例以实际 `125000/250000 MiB`、20pt 字体覆盖经典/原生的新附着与实时更新；错误前后外部矩形和恢复结果被检查。没有改变横向文本排列。

2. **保留宿主时的 DPI 坐标契约。** `resolve_root` 在两种 lease 证明前进入已保存宿主 DPI context；进入失败不采用旧证明；RAII 退出时恢复调用者 context。两个私有桌面 resolver 用例建立真实 HWND、lease、owned state witness 和受控设备清单，通过公开 resolver 检查 caller/host awareness 不同、原选宿主保留与调用者 context 恢复。有效行为 RED 在宿主 DPI 144 时重现两种后端错误返回主任务栏；加入 guard 后两者 GREEN。

   此 unit fixture 用 regular owned child 建立“已经附着”的前态，不声称验证 layered-child 的公开 attach 路径；后者由 integration suite 覆盖。此前尝试 unit executable 直接创建 layered child 返回 `create taskbar child ... 0x00000000`，仅是 setup-blocked；线程激活既有 manifest 也未解决，原因未确定，不把缺少 manifest 当作已证实根因。最终未保留 activation、附加 dev feature、生产 manifest/linker 策略或新公开 API。

3. **隐藏根的当前设备角色。** 外部元数据快照保留活动 adapter 的 primary 标志，且仅当该 adapter 恰有一个活动 monitor interface 时记录角色。旧根保留要求所选设备恰有一个已证明 nonprimary 角色、当前恰有一个 primary 角色，以及既有设备/根/lease/witness 证明。缺少 root mapping 时，实际主屏重分配、未知/冲突角色或移除都回退新主根；角色明确的临时隐藏副屏仍保留。缺失 mapping + 设备已变主屏的 RED/GREEN 和 unknown/conflict/connected-secondary 对照均已记录。

验证：target resolver 5 个检查、taskbar display 48 个私有桌面/集成检查、既有 native memory-bitmap renderer 5 个检查在修正后通过。保留第一次 Clippy 发现的 fixture 内 import 位置失败；移动 import 后再次严格 all-target Clippy，并执行 fmt check。最终命令、退出码、源码/日志 SHA256 与修正提交 SHA 保存在外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket36-review-fix-handoff-20261025.md`。所有运行使用独占 cache20、incremental1 / jobs2，没有运行完整 Cargo suite 或实际桌面验收。

62 候选中横向像素集合比较的原始失败与两次有界复查仍保留，原因未知；本次修正后 renderer suite 只执行一次并通过，不由此推断原失败原因或既有 flakiness。实际版本、布局、自动隐藏像素/点击、纵向 DPI/副屏组合与 Explorer 5 秒恢复继续按原票的物理证据边界处理。
