# 26: XML 与透明图片皮肤兼容

**What to build:** 用户继续使用基准中的 XML 皮肤和透明 PNG 背景，看到正确监控项布局、透明效果及保存后的外观。

**Blocked by:** [25：INI 皮肤兼容](25-legacy-ini-skins.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-17：XML/PNG 实施、独立参考 / 私有原生验证、一次当前 144 DPI 的被动实际合成、两轴审查及 P3 窄复核和合流已完成，Progress 为 resolved；Status 保持 ready-for-agent。实际系统 DPI 过渡、多屏及七天试用未提前宣称通过。

## 验收条件

- [x] 读取基准 XML 皮肤定义并绑定已有监控项，不新增旧 DLL ABI 或通用插件兼容层。
- [x] PNG 透明背景及其不同大小布局按基准语义显示，既有 INI/BMP 皮肤仍可使用。
- [x] 尚未实现或不可用的监控项明确处理，不能把缺失数据伪装为实时零值，也不丢弃后续可用的布局配置。
- [x] 字体、文字位置、颜色和缩放在代表性皮肤上有渲染对照，切换和重启不破坏选择。
- [x] 损坏图片或无效 XML 返回可定位错误，程序继续可操作，原资源不变。
- [x] 验证 INI 与 XML 两类皮肤、透明边缘、大小布局和不同 DPI；记录实际覆盖的皮肤样本与差异。

## Comments

2026-10-17：25 的两轴独立审查及合流复核通过后认领本票；专属实现者待协调器分配。新工作树从本次干净集成 HEAD 建立，保留既有 INI/BMP 与 typed 显示记录，不把 25 的单屏 144 DPI 观察当作本票 XML/PNG 或真实 DPI 过渡验收。

## Answer

2026-10-17：`7b023f2` 已无冲突合入为 `6332742637550175b45cf3ad1a4dea0efe3cdaba`。规格 0 发现；规范 P3 四处 SAFETY 文档在 `f8471c82` 修正并获独立窄复核 PASS。精确 `ef2ef99b` 汇合后 72 项针对性 / 214 项全目标通过、2 个既有 ignored，fmt、strict Clippy 与 bins 通过；最终 `9094ee2` 仅默认标签与公共回归，先 red 后 6 项 XML green，格式 / diff / 最终 build 通过，没有冒称该字面量后再跑全套或实际桌面。见 [合流复核](../evidence/26-merger-review.md)及[实施 / 原始记录](../evidence/ticket26-xml-png-skins.md)。

1. XML：按固定 Lite XML 优先级、布局 / 标签 / 颜色和原有 typed 项绑定；未知 / plugin 映射仅保留配置和不可用状态，没有旧 DLL ABI。
2. PNG / 旧格式：PNG 成对解码选择、失败后成对 BMP fallback、原始居中 FILL / alpha 语义及 PNG/BMP 共用可选 mask；私有 production `set_skin` 验证 PNG ↔ BMP ↔ default 模式切换及 HWND 可用。
3. 不可用项：总速率 / 今日流量 / 未知节点保留位置与文字并显示不可用，不伪造 0，也不阻止后续已有项；`today_traffic` fallback 已由合并者直接核对原 `IDS_TRAFFIC_USED` → `总流量`，有公共 reader/text red/green。
4. 外观 / 保存：原 `xml_test` 与 `0默认皮肤` 的 small/large、默认 / 字体颜色标签覆盖、显式 96/144 DPI 共 16 个参考帧，379,320 像素 0 差异；公共 store 重开与选择 / 四字段覆盖保留回归通过，沿用导入收据原生选择保护。
5. 错误：XML 文件 / 位置与损坏 PNG pair / BMP fallback 有明确诊断；失效资源在替换前保留可操作原生窗的路径有测试，未声称任意后加载 Win32 错误都能回滚。原 fixture 字节和用户资源不写回。
6. 实际边界：一次被动 owned-window 运行 PID 48324、exit 0，四个当前 144-DPI 布局共 29,514 非文字背景像素最大差 0，透明 / 半透明 / 不透明均纳入；无输入 / 前景改变。它与 96/144 受控参考、私有切换和 25 的原 INI 实测相互补充；不等同于真实 OS DPI 改变、多屏、旧插件像素或七天试用通过。

2026-10-17：独立工作树实现完成，最终代码 `9094ee284b6ab41b7aa2edea1086427f7a9f413e` 已合入根 `87f6da8a`。Spec 审查无可操作发现，Standards 的四处 GDI+ Drop 安全注释已修复并复核。完整合流门禁覆盖 `ef2ef99b`：72 项共享聚焦测试与 214 项全目标测试通过、2 项既有手工测试忽略，fmt / 严格 Clippy / 二进制构建通过；之后仅修正基准 `today_traffic` 默认标签“总流量”，公开回归先红后绿且全部 6 项 XML 测试通过。16 个原样样本帧（96/144 DPI、大小布局、默认/覆盖外观）共 379,320 像素与独立 GDI+ 参考完全相同；授权一次的被动原生组合观察在当前真实 144 DPI、4 种样本/布局上验证 29,514 个自有背景像素 RGB 差异为零，PID 48324 已退出。没有修改系统 DPI，不宣称真实 DPI 过渡或第二显示器已验证。资源、精确源代码与 EXE/PDB、原审查报告及覆盖差异详见 [26 验证记录](../evidence/ticket26-xml-png-skins.md)。Progress 与验收勾选留待独立合流者核对后更新。

