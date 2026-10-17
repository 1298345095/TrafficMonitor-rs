# 44: 进程排行的完整交互

**What to build:** 用户可通过透明任务栏区域或主悬浮窗悬停查看排行；弹窗避让提示、正确保持与隐藏，并随主题和 DPI 调整。

**Blocked by:** [12：任务栏进程显示与排行](12-process-taskbar-ranking.md)；[24：主悬浮窗及日常操作](24-floating-window.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-17：公共/私有原生回归、v2 有效的固定/取消、浅深色、右键与保存结果，加上经独立视觉复核的 v3 当前 144-DPI 底边提示完整共存，覆盖六项验收。原 v2 提示裁切失败材料原样保留；跨 DPI 证据为私有布局/消息，不冒称真实 OS 缩放过渡或真实采集已测。

## 验收条件

- [x] 提供基准的可选透明任务栏点击区域及宽度设置，不显示可见进程项时仍能作为排行入口。
- [x] 主悬浮窗悬停和任务栏点击能按基准打开排行；鼠标在相关区域移动时保持或隐藏的行为一致。
- [x] 与主程序原生提示同时存在时进行避让，提供适用的提示开关，不造成互相遮挡。
- [x] 右键或离开相关区域等基准关闭行为可用，弹窗不抢走无关输入或不断反复弹出。
- [x] 固定宽度、长名称、系统深浅主题和跨 DPI 布局保持可读，已有排序与数据可用状态继续正确。
- [x] 相关设置保存并应用此前导入值；验证不同入口、边缘位置、提示共存、主题切换与隐藏。

## Answer

实现透明任务栏区域/宽度、主悬浮窗与任务栏排行入口、400ms 悬停/300ms 离开保持、固定/取消、菜单抑制、原生提示开关与避让、主题及局部 PMv2 布局、独立设置保存和具体 host 保留导入。既有排序、有效零值/中断状态和长名称固定宽度保持。六项逐条证据及边界见 [最终验收映射](../evidence/44-ranking/final-acceptance.md)。

全目标 224 passed / 0 failed / 2 个既有 intentional ignored，strict Clippy / fmt / diff 检查通过；提示下缘修正两轴各 0 发现。v2 的有效实际点击/主题/菜单/保存项与 v3 的修正边缘项按各自源码身份组合，不覆盖旧失败。v3 冻结 `83ef463` 只执行一次 hover，当前144DPI，2.0678729秒输入；完整 tooltip/popup 截图由协调器独立视觉接受，正常 Exit0、指针/线程上下文恢复、PID11260 消失。合入 exact integration `6c2c58b` 后仅补本文档/证据，无源码变化、重建或新实机动作。

私有96/144 DPI消息和高DPI小工作区回归证明布局契约；未切换真实 OS 缩放/主题或跨物理屏，也未以 UI fixture 宣称真实 ETW/正值Top5或基础采样通过。系统主题模式遵循既定 native选择；实际 Light→Dark 使用应用自有 Options。此前 host TransparentArea/提示开关保留导入已贯通；ProcessNetMonitor 精确选项转换供后续20调用，不宣称20的真实插件设置/历史导入已完成。

## Comments

2026-10-17：协调器在 12 完成独立审查及合流验收后认领本票；已分配独立 managed worktree `ticket44-ranking-interactions/TrafficMonitor-rs`、分支 `codex/ticket44-ranking-interactions`，精确基于干净集成 `33f7997d17b5494f4b2f3a2678eab547ccd300ba`。不与 25 的 INI 皮肤工作树共用写入，并在具体显示与悬浮窗 DPI 接口协调。认领仅表示实施启动，不表示实际主题、DPI 或悬停验收已通过。

2026-10-17：已合并集成 `99f5b640`；207 个全目标测试、严格 Clippy、格式与差异检查通过。源修正 `3157334` 保证部分布局失败时字体仍被所有，`04116b6` 保证较小工作区中的整个固定布局与底部按钮可达。实际旧样本 `17a2dbe` 的失败、截图、退出及鼠标恢复证明与私有提示 HWND 选择复现分别保留。见 [验证记录](../evidence/44-ranking-interactions-verification.md)。此记录不表示所有实际交互已经验收。

2026-10-17：最终 `a46d1f2` 已由专属合并者无冲突合入为 `f694e179afa58935ce648866390b84c4d244888d`；生产源码等于独立审查的 `aff675a`，诊断测试等于已验证 `e3ec1d1`。原始规格 P2 / 规范 P3 与各自源码关闭 PASS 均原样保留；合并者核对 207 项通过 / 2 个既有 ignored 日志，source equality、diff whitespace 与 fmt 通过，未重复全套或执行实际 UI/input。见 [合流记录](../evidence/44-merger-review.md)。私有提示复现仅建立 helper lookup 歧义，未将旧失败变为共存通过；修正 fixture 仍未执行。Progress 与验收框保持未完成。

2026-10-17 提示下缘修正合流：两轴各 0 发现的 `41fef0ac` 经证据尾部 `83ef463` 无冲突合入为 `f5df7237c317a276cf9c9589f5183689825535bb`，生产 / examples / tests / build 身份一致。全目标 224 passed / 0 failed / 2 个既有 ignored、strict Clippy / fmt 及私有 tooltip red/green 已核对；合并者 identity / whitespace / fmt 通过，无重复全套或实际输入。V2 的固定 / 取消、保存浅深色、右键及 popup/footer 事实有效，但 raw `qualified_coexistence` 因 tooltip 超出物理屏幕而不接受为完整共存通过；原始材料与 qualification 不改写。见 [edge 修正及合流记录](../evidence/44-ranking/tip-edge-fix.md)。修正源码新的实际 edge 验收尚待协调，Progress / 验收框不变。

2026-10-17 最终收尾：用户明确批准 ≤30秒 hover-only v3，冻结 EXE/helper/native 哈希及 fresh store 先核对，实际只执行一次，无点击/菜单/主题/缩放/服务操作。协调器独立查看 raw report/两张PNG，接受当前144DPI完整提示、排行/footer及互不遮挡；清理一致。按 [六项映射](../evidence/44-ranking/final-acceptance.md) 勾选并 resolved，README 合计23/48。旧失败原件、执行前 receipt 与新 raw/hash身份均分开保留。

2026-10-17 专属合并者已核对六项映射、两张完整可读 PNG、五份 raw 的外部 / 复制 SHA 与提交 blob 字节，以及旧失败记录未变。仅 docs/evidence 的 `b4e9b1f` 无冲突合入为 `8cad112f61a5c8e3910b907d1d1958c317f7bfe6`，保留 `4421e6d` 的 03/11 工具；无 source / examples / scripts / manifest / build 改动，不重建或重复实机 / suite。48 票依赖核对仅本票新增 resolved，合计23，无新未认领前沿。

