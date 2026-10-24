# 46: 界面语言切换

**What to build:** 用户统一选择主程序及进程监控界面的语言，重启后保留，缺失翻译时仍显示可理解文字而非空白。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)；[24：主悬浮窗及日常操作](24-floating-window.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 专属merger已核父11 / 24完成、原六AC与187受测输入对象及完整门禁，ff-only合入final `a2f086e2`，runtime等于 `1420c4a`，正式resolved。统一选择下次启动生效，当前active locale保持不变；真实English覆盖 / 中文回退 / custom与retained保护及private原生验证齐备。Status / Blocked by不变，28 / 48；不因本票关闭38或10 / 14的独立实机条件。

## 验收条件

- [x] 提供统一语言选择与保存，主界面、任务栏菜单、设置、进程详情和主悬浮窗遵循所选语言。
- [x] 按基准范围识别语言资源和实际覆盖项，保留中文回退及现有英文能力，不把未提供的翻译标为完成。
- [x] 缺失语言、缺失单条翻译及格式不正确时使用明确回退，不影响功能运行。
- [x] 用户自定义监控项文字与内置翻译分开处理，不因切换语言无提示地覆盖自定义标签。
- [x] 已有导入的语言设置可应用，进程监控及归属地等已实现界面跟随统一语言选择。
- [x] 验证切换、重启、缺失翻译及长文本布局；后续新增界面沿用同一约定，不重新引入插件语言 ABI。

## 实施计划与既定测试接缝

1. 按原票及已确认规格，先以公共 catalog / 语言偏好 Interface 逐行为 red→green：设置保存、下次启动统一生效、中文回退 / 真实英文覆盖、缺语言 / 缺条 / 格式错误，以及16 retained语言导入保护。20尚pending，不暗中新增旧插件导入或独立第二语言设置。
2. 先接主窗口、任务栏及非共享UI；38 / 39各自审查合入root后再吸收其实际字符串并协调进程详情 / 操作 / 归属地接线，最终不以这些界面未覆盖而提前闭票。内置默认标签与皮肤 / 用户override保持分离，稳定机器标识和原始数据不翻译。
3. 通过公开模型 / store验证回退及custom保留；英文 / 中文原生fixtures用独立子进程及UserData，在不可见私有desktop验证长文本、重启保存和实际控件文案，避免全局locale污染并行测试。无当前桌面 / 输入 / 服务写入 / 采集 / CPU / 网络动作；所有未完成条件继续保留。

## 作者关闭建议

2026-10-23：六条原验收完成，建议唯一integration merger合入后将Progress改为resolved；本分支仍保留in-progress表示尚待集成。受测runtime冻结为`1420c4a4d6b1609655bccbe9f22db76abd983b8c`，最终77个outer harness：280 passed / 0 failed / 7 ignored，严格all-target Clippy、fmt与diff检查通过。原Spec一项P2、Standards一项P2及一项P3均已修正并由原两轴独立narrow closure确认0 findings。完整覆盖、中文回退/真实English边界、Host16导入保护、custom原文、实际私有English/CN重启与长文本、初次失败及fixture清理诊断见[46验收记录](../evidence/46-localization.md)。合入root `87dd51bbebe58af6909bbeda0fcd0eae66c2e683`的变化仅为文档，生产/test/Cargo/build/内嵌资源与受测142保持相同；未因docs重复门禁，未做当前可见桌面/输入/真实DPI/性能实测。20及38的独立待办没有被本票关闭。

## Answer

原六AC复核完成，最终 `a2f086e2c015a1e964a0da724b409411ddd8f382` 已合，正式resolved。逐项来源见[实施记录](../evidence/46-localization.md)及[合流复核](../evidence/46-merger-review.md)：

1. 统一pending设置持久化、下一启动初始化immutable active locale，主界面 / 任务栏 / 设置 / 详情 / 主悬浮窗使用同一catalog；不自动重启或更改Windows语言。
2. 原Host / PNM资源范围已调查，实际1032 English entries与中文回退核准，不虚称18文件 / 17tag全部支持。
3. 缺语言 / 单条 / 空项 / 坏格式及占位符集不符有明确回退，输出非空中文，raw参数数据保留。
4. 内置缺省标签与用户 / skin明确文字分开，INI/XML / native override保留，不按文字相等猜来源。
5. Host16 retained导入保护native选择，显式Replace及新版保护 / 真实Host Replace后重开有red→green；已实现进程 / 连接 / 签名 / 操作 / 归属地接统一active locale，20独立。
6. English/CN独立fresh child、private production文字 / 列 / GDI长文本 / 日期无重叠 / 保存重启验证齐备；旧caption失败与DPI fixture ERROR_BUSY诊断、专属线程修正原件完整保留，无新ABI。

冻结receipt hash577288BF…BB6E1E9、187对象、15 raw身份及77 outer harness280/0/7均核对；原两轴P2/P3与额外pending reopen / fixture修正已独立closure PASS0。合流fmt / diff通过，未重跑suite / build / native / 当前桌面 / 服务。28 / 48，父票与原Blocked by保留；40可用稳定语言契约继续实现，38 / 10 / 14 / 23 / 48未因此完成。

