# 50: 浮窗不透明度与越界选择

**What to build:** 用户按固定Lite基准调整主悬浮窗的不透明度、决定是否允许拖出屏幕边界，立即看到效果，重启后保持，并可继续从现有恢复入口找回窗口。

**Blocked by:** [24：主悬浮窗及日常操作](24-floating-window.md)；[26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[16：原版配置导入](16-import-host-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** resolved

**执行状态：** 2026-10-25固定bb45第一批根门禁通过，独立合并者按原六AC及父24/26/16已resolved完成闭票审计，Progress为resolved。Status及Blocked by保持；原失败、审查、诊断及未测环境范围保留。

## 验收条件

- [x] 在普通权限的现有浮窗设置/菜单提供基准100%、80%、60%、40%不透明度和允许越界开关，菜单/控件状态反映实际选择，不依赖采集服务。
- [x] 修改后立即作用于当前浮窗；BMP与PNG都正确组合窗口透明度和既有透明边缘，允许越界开/关分别体现基准位置约束；既有置顶、锁定、穿透、全屏隐藏及恢复入口继续可用。
- [x] 新选择与适用位置保存到独立用户数据，关闭重开/应用重启后恢复；不以环境/DPI bookkeeping覆盖用户明确选择，不改皮肤原件。
- [x] 从已确认保留导入中按原版语义应用transparency/alow_out_of_border，有效新版原生选择优先；无效或暂不能应用的旧值保留并说明，不重读/改写旧配置或静默覆盖新版状态。
- [x] 无效设置、保存或窗口应用失败显示具体结果，保留可操作状态，不把仅内存生效报告为已持久化；关闭越界或使用恢复入口可回到可访问位置。
- [x] 用适当边界fixture及代表BMP/PNG实际显示验证四档、越界切换、保存重开、导入保护和失败反馈，记录实际DPI/构建/未测范围，经独立Spec/Standards双审；不扩为全显示器矩阵或重审整个24/26。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-24：实施候选已在独立分支完成并真实合入 canonical `6ce43205`；最终非MD源码 `9162bc68317629867d4f853ed6aee72c2b04944e` 的本票41项定向回归、fmt、strict all-targets Clippy和diff检查通过。原4a候选、自查恢复修正、独立诊断finding的公开RED→GREEN、真实merge冲突与冻结EXE/PDB/原始日志均见 [50实施证据](../evidence/50-floating-preferences.md)。原双轴审查及新fix/merge的窄closure由根协调，未在本票自称完成；AC保持未勾、Progress保持in-progress。实际私有HWND DPI144，未操作当前输入桌面，未将PNG源参考及ULW成功更新冒称当前桌面DWM复合实测。

2026-10-24 根全门禁追加：原0b门禁失败保留，hidden child实际空正文断言已通过捕获和同HWND/PID的5ms前后观测定位为fixture readiness竞态。最终非MD源码b48仅改desktop_exit fixture的输出捕获和非空正文ready等待，原内容/持久化/恢复/退出语义断言保留，产品src无diff；有限20次单例及最终9项desktop_exit、定向strict/fmt通过。见 [诊断补充与新冻结manifest](../evidence/50-root-gate-diagnosis.md)。新的独立窄closure与再次根集成门禁待根确认，不以偶然单次GREEN闭票；Progress及原AC保持不变。

## Answer

2026-10-25：canonical从clean0bab05d ff-only合入受测 `bb45deafdac142f4415adca8da2c187e943c097d`。原双轴发现、恢复/Windows错误修正、正文ready及语言fixture生命周期/证据归因闭环均独立核对；唯一成功根门禁fmt/strict all-target Clippy/tests均0，合并者独立FIFO重汇99目标、453 passed/0 failed/7 ignored、460 announced。按[第一批合流及原六AC审计](../evidence/20261025-first-batch-merger-acceptance.md)正式完成50；四档/边界/保存/保留导入/失败反馈及50+53联合回滚均有受控证据。私有实际144DPI、PNG原生更新/参考alpha不冒称当前桌面DWM复合、真实OS DPI过渡或全显示器矩阵；本票不新增这些门槛。原0b/3c失败及无效probe15归因撤回原样保留。本次闭票仅docs/身份/日志复核，没有新build/test/native或系统操作。

