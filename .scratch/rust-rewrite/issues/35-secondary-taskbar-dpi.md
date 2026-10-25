# 35: 副屏选择与跨屏缩放

**What to build:** 用户选择主屏或一个副屏的任务栏显示，显示器和 DPI 变化后仍可使用；目标副屏消失时回到主屏。

**Blocked by:** [33：Windows 10 原生任务栏](33-windows10-taskbar.md)；[34：Windows 11 原生任务栏](34-windows11-taskbar.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 设置中可选择主屏或一个副屏任务栏，保持基准的一处目标显示语义，不擅自扩展为全部屏幕同时显示。
- [x] 切换目标后释放原位置并在新位置显示，用户选择可保存和恢复。
- [x] 显示器增删、编号变化及目标失效得到处理，副屏移除后按基准回退主屏。
- [x] 跨显示器 DPI 变化后布局、文字和命中区域一致，已有显示与恢复要求继续满足。
- [ ] 验证原生 Windows 10/11 路径并记录适用版本；StartAllBack 的相关布局按实际可用环境验证。
- [ ] 保留双屏选择、不同 DPI、副屏拔除及任务栏重建证据；设备不足时不把模拟结果表述为实机通过。

## Comments

2026-10-25：依用户2026-10-24已授权、父票代码已实现且经独立双审即可先行编码的例外认领35。33现有classic机制已有[独立双审的代码就绪性](../evidence/33-merger-review.md)，merger重读原两轴PASS0/audit并复核历史四blob、1075非MD对象摘要及9f→112非MD零差异；这是当时源码等价，不宣称当前taskbar与旧33逐字相同。当前34 NativeLease core已于 `42c5eb01aa5d7b381230fac634ebeac343eec184` 经两轴closure PASS0及精确根503-pass全门禁接受，保留classic priority/geometry policy，见[34代码合流收据](../evidence/20261025-native11-core-code-acceptance.md)。因此只先推进35的一处主屏/一个副屏目标选择、保存/切换/失效回退与目标DPI实施；不将33/34视为正式resolved，不改变原Blocked by、Status或六AC，当前仍35/56 resolved（原主线31/48）。只读基准与接缝准备为外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket35-36-source-preparation-20261025.md`，SHA256 `DA7F8259BD245ADB8BD91458261A5730613F2B19C8E0A63CD4947CE523A50616`；须以已合34具体接口继续核对，不复制其lease算法。现有历史只见主屏，未确认真实第二设备，不把fixture当双屏/不同DPI/拔除或Native10/11/SAB实机通过。36仍等待35已实现双审，不在此次认领。此提交仅docs claim，无实现/build/test/当前机器枚举或系统/桌面操作授权。

2026-10-25 code-only接受：专属merger从cleanb5f3ce3 ff-only合入final union `26fa6a02c2f5e1767047a9adbcb2cb0eea230786`，零手工hunk。单目标device identity/保存及有效primary fallback/legacy once-binding/selected-root DPI路径已实现；原Spec两P2（失败旧release跨retry、refusal文本兼容）均在493双轴closure PASS0关闭，原Standards PASS保留。234compiled输入逐项等根受测493，独立FIFO重汇102harness/522passed/0failed/7ignored/529announced；8combined PS pass后final只3MD变化，50final/13closure artifacts hashes已核，见[35代码合流收据](../evidence/20261025-ticket35-code-acceptance.md)。不重Cargo/build/PS，不把旧34 f032真实run03当35当前物理双屏/target切换通过；本票六AC全open、Blocked by33/34/in-progress/35of56（主线31/48）保持。原715/P2/RED/Native34失败raw保留；36另行例外认领，本合流无实机/拓扑/系统/网络/服务/cleanup。

2026-10-25 原AC审计更正：独立Spec audit核准原AC1–4的行为已由accepted493/双轴closure/522 gate所绑定的owned combo、save/reopen、classic/native target switch及failed-release veto、controlled topology与target-DPI/bitmap/hit/recovery fixtures支持。按[原AC证据收据](../evidence/20261025-ticket35-original-ac-audit.md)只勾1–4，限定受控证据；前述“六项均physical/全open”为阶段历史，不能给原前四条另加人工门槛。AC5–6的Native10/11/SAB版本matrix和真实双屏/不同DPI/拔除/重建记录仍缺、保持open；没有物理unplug/mixed-device新结果，旧34f032主屏结果不冒充35。原AC正文/Status/Blocked by33,34/in-progress、36claim及35/56（主线31/48）不变；本次docs-only，不重任何测试/编译/实机查询。

