# 53: 浮窗深浅主题皮肤

**What to build:** 用户为系统深色和浅色分别选择已有浮窗皮肤，开启自动适配后随系统主题切换，手动选择和此前导入设置均能按明确规则保存使用。

**Blocked by:** [26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[16：原版配置导入](16-import-host-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** resolved

**执行状态：** 2026-10-25固定bb45第一批根门禁通过，独立合并者按原六AC及父26/16已resolved完成闭票审计，Progress为resolved；原Status、Blocked by及此前认领/验证范围记录保留。

## 验收条件

- [x] 在现有皮肤设置提供自动适配开关及深色/浅色两套皮肤选择，使用已有INI/BMP与XML/PNG读取能力；只补选择策略，不新增皮肤格式、下载站或插件框架。
- [x] 开启后立即选用当前系统主题对应皮肤，并在主题变化时切换；关闭后按明确手动皮肤选择工作，保留大小布局和适用覆盖设置，不改变采集/历史链路。
- [x] 开关、两套选择及明确手动选择规则独立保存，关闭重开/重启恢复；主题切换本身不被误记成用户重新选择，也不丢掉另一套皮肤。
- [x] 依据已有定位约定应用已确认保留的skin_auto_adapt/skin_name_dark_mode/skin_name_light_mode；无法解析的名称保留并显示原因，新版原生选择优先，不重读/改写旧配置或误匹配皮肤。
- [x] 对缺失目录、无效皮肤、读取/渲染或保存失败给出明确结果并保留可用外观/手动修复入口；不把未载入目标皮肤报告为已切换成功，不修改皮肤原资源。
- [x] 用代表INI与XML/PNG样本验证开关、双向主题变化、保存/重开、手动选择、导入保护和失败恢复，经独立Spec/Standards双审；只记录真实执行的主题/DPI/构建范围，不重做26全矩阵。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-25：用户取消本轮50/43/55收尾后的暂停，要求继续。53依正常依赖前沿认领；仅补既有INI/BMP、XML/PNG的深浅皮肤选择策略及保留导入，不重做26全矩阵。实际主题/DPI验证按本票六AC如实记录；本次仅docs认领，不新增实际系统主题、DPI、服务或网络操作授权，不把50未通过的根门禁视为通过。

## Answer

2026-10-25：已随 `bb45deafdac142f4415adca8da2c187e943c097d` ff-only合入canonical；原双审及locale P3两轴closure、50/53/55联合回滚双审、最终组合双审均核准。根fmt/strict all-target Clippy/serial tests均0，合并者独立FIFO核得99目标453/0/7；按[原六AC逐项审计](../evidence/20261025-first-batch-merger-acceptance.md)完成53。原生开关/双目录、有效/手动策略、独立保存、保留导入/原生优先、缺失/坏资源/保存反馈及真实BMP/PNG更新/回滚有证据；系统读取及通知的生产接线经源码/编译核对。实际范围为私有144DPI、合成双向主题值、真实view/控件和locale断言；没有执行真实OS主题切换或生产父窗口主题通知端到端，不把未执行内容写为通过，也不重做26全矩阵或增加原AC之外门槛。本次闭票只有docs/身份/原日志复核，没有新build/test/native或系统操作。

