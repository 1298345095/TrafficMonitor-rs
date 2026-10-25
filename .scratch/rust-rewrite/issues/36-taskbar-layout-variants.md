# 36: 其他任务栏布局

**What to build:** 在基准适用的任务栏布局中，用户使用纵向或自动隐藏等设置时仍能正确查看和操作监控，支持范围有实际验证依据。

**Blocked by:** [35：副屏选择与跨屏缩放](35-secondary-taskbar-dpi.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 先根据固定 Lite 基准及目标系统能力列出适用的上下横向、左右纵向和自动隐藏场景，不把系统本身不支持的布局列为必须实现。
- [ ] 对适用的纵向布局完成尺寸、排列、文字及鼠标区域调整，并保持用户选择。
- [ ] 自动隐藏时随任务栏正常隐藏与显现，不把监控留在错误位置；显现后任务栏内内容可见可操作。
- [ ] 布局切换及 Explorer 重建后重新附着，目标任务栏重建后 5 秒内恢复的要求继续适用。
- [ ] 分别记录原生任务栏与 StartAllBack 的已验证版本、布局和限制；未证实的兼容性不标为通过。
- [ ] 保留切换方向、隐藏/唤出、DPI 变化及副屏相关组合的针对性检查结果。

## Comments

2026-10-25：依2026-10-24用户已授权的父票代码实现且独立双审后可先行编码例外，仅docs认领36。35现已于 `26fa6a02c2f5e1767047a9adbcb2cb0eea230786` 合入：原Spec两P2已双轴closure PASS0、234compiled输入等根受测493且完整522passed/0failed/7ignored，combined8PS亦PASS；见[35代码合流收据](../evidence/20261025-ticket35-code-acceptance.md)。这只满足编码开工条件，35六AC/正式Blocked by仍未完成，不resolve35；36原Status ready-for-agent、Blocked by35及六AC全未勾保持，Progress为in-progress，完成数仍35/56（主线31/48）。范围是已确认适用classic/native布局的axis-aware预约与共享measured paint/hit几何，并保留同generation纯parent平移/隐藏显现时的lease、35单目标意图及failed-release witness；不能以任意resize/换代冒充auto-hide，不强制shell可见或加overlay。只读准备 `E:/RIIR/TrafficMonitor-rs-notes/ticket36-implementation-preparation-20261025.md` SHA256 `D8960D213BBCC42317C299F62062AA3042F3331802F7AD7E4DC7768ABA4F7C71` 及前 `ticket35-36-source-preparation-20261025.md` SHA256 `DA7F8259BD245ADB8BD91458261A5730613F2B19C8E0A63CD4947CE523A50616` 已核；以最终35接口实施。不能从旧Lite横向假设断言当前native vertical在OS上不可能；本机feature availability未查询，按实际暴露的布局记录适用/不可用/未验证。此claim没有真实方向/auto-hide/DPI/副屏操作或物理兼容性通过授权/声明，不把private fixtures充当实机结果。本提交仅两MD，无实现/build/test/当前桌面或系统动作。

