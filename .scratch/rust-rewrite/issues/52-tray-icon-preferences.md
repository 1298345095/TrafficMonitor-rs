# 52: 托盘图标、主题适配与显示选择

**What to build:** 用户选择固定Lite基准的托盘图标、决定是否按系统深浅主题适配和是否显示托盘，并在隐藏/穿透等情况下保留可操作的恢复入口。

**Blocked by:** [01：普通权限桌面程序](01-desktop-basic-monitor.md)；[24：主悬浮窗及日常操作](24-floating-window.md)；[16：原版配置导入](16-import-host-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** in-progress

**执行状态：** 2026-10-25实现/修正/组合双审通过，代码随受测b97d2ba合入canonical；根fmt/strict all-target Clippy/serial tests通过。实际Shell/Explorer/主题验收未完成，Progress仍in-progress、六AC全未勾；Status与Blocked by保持。

## 验收条件

- [ ] 在现有原生设置提供基准可选图标、自动深浅适配及显示/隐藏选择，显示实际选中状态；复用当前应用托盘，不新增常驻程序或插件接口。
- [ ] 显式更改立即更新图标/显示；自动模式按原版适用的白/黑对应图标适配系统主题，手动模式保持选择；隐藏时遵循基准恢复入口保护条件，不让用户失去可操作入口。
- [ ] 独立保存图标、自动适配和显示偏好，重开/重启恢复；Explorer重建后恢复同一有效选择，不重复创建托盘图标或把重建视为用户新选择。
- [ ] 从已确认保留导入映射notify_icon_selected/notify_icon_auto_adapt/show_notify_icon，明确无效旧index或受恢复保护的状态；新版原生选择优先，原件不变，不能把旧index随意套到不同图标顺序。
- [ ] 图标资源、Shell通知操作或保存失败有明确反馈/诊断，菜单/基础监控仍可操作；不把请求隐藏/换图标当已成功，不破坏既有通知点击与恢复入口。
- [ ] 用适当fixture及受控实际操作验证可选图标、自动/手动主题、显示/保护、重开、Explorer恢复和导入保护，经独立Spec/Standards双审；实际系统/版本范围如实记录，不扩大到全任务栏布局矩阵。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-25：依用户继续指示从正常前沿认领52，在普通权限既有应用托盘中实现图标、主题适配、显示选择及保留导入；六AC全部保持未勾。本次仅docs认领，未授予新的当前输入桌面、实际Shell/Explorer、系统主题或DPI操作权限；受控实际验收须另协调，不以fixture替代实机结果，不新增采集服务或常驻程序。

2026-10-25代码合流：canonical从cleanf06d18a ff-only合入 `b97d2ba023121705fdefd4a70ce082fb7b5e8c32`；原Spec两P2/Standards菜单P3均有独立closure，八个作者旧手工union及本批自动交汇有独立双审。根fmt/strict/tests均0，merger独立核得100目标485 passed/0 failed/7 ignored、492 announced；Accepted tracing八组件保持。见[代码合流收据](../evidence/20261025-tray-refresh-peer-merger.md)。原生HICON/fake-Shell/私有fixture/导入和recovery证据只按各自范围保留，不代表物理Shell/Explorer/真实系统主题完成；本票不闭，六AC/依赖/计数不改。本次只有FF及docs/原日志/身份复核，没有新build/test或系统操作。

2026-10-25：独立工作树形成52实现候选，复用现有桌面托盘与原生菜单，嵌入固定Lite六项资源原序，接入SystemUsesLightTheme的0↔4/1↔5适配、独立显示偏好及实际恢复入口保护、Shell请求实际状态、保留快照导入与新版原生选择保护。作者定向46项自动化检查通过，包含真实HICON资源解码与注入Shell边界fixture；未执行当前输入桌面、实际托盘Shell注册/删除、Explorer重启或系统主题/DPI变化。源资源及许可、精确测试数/外部日志、待执行实机包见[候选验收记录](../evidence/52-tray-icon-preferences/acceptance.md)及[manifest](../evidence/52-tray-icon-preferences/manifest.json)。Status/Progress、Blocked by及六项原AC不变；独立Spec/Standards双审与受控实机验收由根代理继续协调，不在此宣告resolved或兼容完成。

2026-10-25：依据78a候选的独立Spec两项P2及Standards一项P3，提交窄修复候选：保留无效旧图标序号的跨启动明确诊断；实际注册/版本协商完成后恢复稳定tray_recovery事件，初次注册另记tray_register；新托盘子菜单在父菜单成功接管前由既有PopupMenu守卫。新增启动重试RED与真实原生菜单资源泄漏RED均有对应GREEN，原私有桌面恢复退出RED的同一用例GREEN；本轮仅定向10项通过，严格lint/格式检查通过，不扩为全套或实机矩阵。原manifest/报告/日志保持，补充[review-fixes](../evidence/52-tray-icon-preferences/review-fixes.md)及[精确日志与hash](../evidence/52-tray-icon-preferences/review-fixes.json)。独立原轴关闭复核、正式实机验收及六项原AC仍待根代理协调；Status/Progress与原AC不变。

2026-10-25 reviewed V2 external driver实际一次失败，见[限定收据](../evidence/20261025-ticket52-actual-v2-driver-failure.md)：controller ready后helper Body-only AST导入丢inline参数，DiagnosticText unbound；workflownull、六choice/hide-show/restart未开始且无图，不归为产品tray bug。V2修正后的owned normal cleanup exit0/DPI restore/preservation通过；raw normal_exit_log_verified=false保留，独立后置private log normal_exitok/原PIDbirthgone证据分开记录。14raw hashes及packet绑定已核，旧Spec/Standards FAIL、V2双PASS及实际failed raw不覆盖。author仅准备V3参数保留/作用域导入与纯函数回归、无实际retry；六AC/Progress/Blocked by/35/56（主线31/48）不变，本提交无source/build/test/nativequery。
2026-10-25 [V3部分/V4通过限定收据](../evidence/20261025-ticket52-v3-partial-v4-success.md)：V3首34532实际完成六choice/hide/show/normalExit，restart39096 initialSome5后imagePath null失败；workflow=null不是早期步骤未执行。V4 Standards旧stage误句由独立addendum纠正、原报告保留。V4双审后实际driver0，28932→24312完成auto-off/0..5actualSome(n)/hideNone+自有floating恢复入口/show5/同prefhash重启initialSome5，两normalexit0/原birthgone/DPIrestore/preservation通过。八crop全部chevron、resourcevisualfalse，不能当六资源或pixelabsence证明；仅bounded handler/Shellack/save/restart正面partial evidence，主题/Explorer/menuchecked/导入/故障矩阵未补齐。24+26raw hashes核准、旧V2/V3失败保留，六AC/Progress/Blocked by/35/56（主线31/48）不变，本提交无source/build/test/nativequery。
