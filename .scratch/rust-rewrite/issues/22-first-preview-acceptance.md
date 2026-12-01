# 22: 首版集成验收

**What to build:** 针对实际 ZIP 和对应构建，验证用户日常任务栏流程、两套数据导入、服务恢复与诊断，形成首个可试用版本的可复查结论。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)；[07：崩溃材料与构建关联](07-crash-artifacts.md)；[10：UDP、IPv6 与网络归属](10-udp-ipv6-network-attribution.md)；[12：任务栏进程显示与排行](12-process-taskbar-ranking.md)；[13：进程连接详情](13-process-connection-details.md)；[14：采集故障自动恢复](14-collection-service-recovery.md)；[15：登录自启与采集生命周期](15-login-and-session-lifecycle.md)；[16：原版配置导入](16-import-host-settings.md)；[18：宿主历史流量导入](18-import-host-traffic-history.md)；[20：进程监控设置与历史导入](20-import-process-monitor-data.md)；[21：ZIP 分发与服务维护](21-zip-and-service-maintenance.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** pending

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 用实际交付包验证未安装服务时的普通权限启动、基础指标、设置和导入；取消服务安装授权后仍可使用基础功能。
- [x] 在首版目标 Windows/StartAllBack 环境验证持续嵌入，记录 Explorer 重建到恢复显示的实际耗时，每次要求不超过 5 秒。
- [ ] 安装服务后验证进程排行、实时详情、连接、历史及已支持的协议/地址族，并确认登录、退出和注销期间的采集行为。
- [ ] 分别验证主程序配置、主程序历史、进程监控设置和进程历史的导入、重复导入及重启恢复，核对原数据未变。
- [ ] 执行服务退出、采集停滞、网络切换和休眠恢复检查；基础监控持续可用，恢复不重复提权或累计。
- [ ] 从默认日志还原普通启动、主动退出及服务故障恢复；检查日志轮转、调试开关和可匹配构建的异常材料。
- [ ] 记录构建、环境、步骤、预期、实测、日志位置与未通过项，未实测的场景不标通过；这里只验证，不把遗漏功能揉成无边界实现任务。
- [ ] 只有首版要求全部通过才交给 23 日常试用；本票的专项检查不能替代 7 天真实试用。

## Comments

2026-10-26：当前正式静态ZIP已pipeline成功并独立Spec / Standards PASS0；clean source `2550111aa6631a6cea4ff7c332a021a7111dfb4a`、BuildID `0.1.0-2550111aa663-1793078419179`、ZIP SHA256 `25420ED2B655F2E4C5DD299DA4A1ACEC0A4F0569E7C22D66811F5259EFE45265` /35,473,045B及12文件fresh extraction身份已核。source包含已接受flicker修复，后来214714b仅.gitignore不冒称编译source；见[当前静态包准备收据](../evidence/22-current-static-package-preparation.md)。`binary_launch_performed=false`，没有产品 /GUI /UAC或本包运行接受；既有540/0/7及17项回归只是历史证据。本票原八AC / Progress pending / Status /依赖和40/56（主线36/48）保持，23七日未开始。实际ZIP normal main固定KnownFolder LocalAppData，不支持portable/data-dir，旧dev wrapper不替代actual ZIP；现场窗口另协调，TUN许可不自动沿用。

2026-10-27：实际2550111 ZIP phase1已在明确授权下完成普通无服务启动 /唯一一次安装UAC取消、四类样本首次及重复导入、两次原handle正常exit0 /重启存储读回；59文件冻结manifest `957513B3392BF220FFAFC95693AB03BED89E2EA544FC6C4F6F76F7F2F38889DD`及独立实际双审接受限定组件事实，详见[阶段结果与已完成清理](../evidence/22-current-zip-phase1-result.md)。近30天截图为进程名汇总worker.exe上行120 /下行240、无逐日日期列；此前让用户找日期的说明已纠正，主500ms /宿主各UI值不扩大成人证。用户报告ProcessDetails闪烁，该未通过项转最小修复；`5fa549b`固定三文件已独立双审PASS0并ff-only合入，见[代码接受收据](../evidence/process-details-history-flicker-code-acceptance.md)，实际可见fixed-only观察仍pending，dev冻包不是新正式ZIP。

restore01为RESTORED：19settings原presence/bytes、两owned import null、宿主新增native与进程19rows /原3sessions保留；最终Main0 /SCM0 /fixedfalse /own Run absent，无未完成清理。默认日志仅metadata /normal markers，不冒称AC6。本票原八框 /Progress pending /Status /Blocked by、23及40/56（主线36/48）不变；其他现场项仍待后续协调，旧包结果和原失败不回填，本次merger无新测试 /build /native /产品或实际操作。

2026-10-27后续ProcessDetails：5fa正确wrapper实际观察仍闪烁，默认页 /近30天均失败，冻结manifest `6C3127CE66FF1F2CB9F997EB31404F79D89E1E357B44C473502791EDA7B3F494` /34文件和用户原话保留。完整controller路径修正`b618b2f`经独立源码双审PASS0、16项不同测试 /最终八项复验后ff-only合入；随后正确dev wrapper固定两模式观察获用户“没问题了”，manifest `FB79961C55B1ABD58AD021103B5674F967CF646DC2EE63D8A8DDC417592F622A` /36文件及实际双审PASS，原handle exit0 /user_exit /taskbar Restored /normal_exit，无本轮清理义务，详见[失败保留、完整路径修复与限定人证](../evidence/process-details-history-flicker-code-acceptance.md#后续5fa实际观察失败原结果保留)。50.151267秒是lifecycle，不是单页连续观察计时；无active collector /全theme /actual ZIP或整票接受推论。新static ZIP仍另行pipeline，尚不记通过；先前255 phase1恢复独立保留。本票原八框 /Progress pending /Status /Blocked by、23未开始及40/56（主线36/48）保持。

2026-10-27最新正式静态包：b618 clean source /tree已由现有pipeline一次构建完成、独立artifact Spec /Standards PASS0；BuildID `0.1.0-b618b2f571e5-1793128295145`，ZIP 35,544,875B /SHA256 `D00D509BF025D6AEE3B452BC15A8C77FD8CF204F677A6CFB997AD1622E43D03F`，receipt `9005E9D1EAC44012160E71A84501AE87868079679280719C24B0B03DBBDD23CF`，12文件及符号 /compiler-authoritative身份齐备，见[最新正式包收据](../evidence/22-current-static-package-preparation.md#2026-10-27后续b618当前正式静态包)。`binary_launch_performed=false`；FB799 devwrapper人证及旧255 actual phase1不移作此新release ZIP运行结论，上段“pipeline尚未完成”为当时历史。当前stageA仅离线准备新ZIP基本 /单次Explorer重建最小计划；本包普通 /SAB、服务 /生命周期、网络 /sleep /diagnostics等原runtime条件仍需具体后续窗口。原八AC /Progress pending /Status /Blocked by、23未始和40/56（主线36/48）不变；无新full suite、产品 /GUI /profile /服务 /Run或实际操作。

2026-10-27 b618正式ZIP StageA已实际完成普通基础显示、一次用户手动Explorer重建后恢复并继续更新、原handle exit0及19settings /历史 /Run保全，无清理义务；45文件manifest `0F8BAB67E509C4D866BFA1B5C8AB8CFF2A494CE4A161FB8B21CEB7B742D132D5`及实际双审接受限定结果，见[StageA实际收据](../evidence/22-b618-stageA-result.md)。watch在新Explorer birth之前timeout，click time未知，≤5秒NOT_ESTABLISHED，日志531ms不替代new-root→visible时钟，也不据此判产品>5秒FAIL。旧255 / devwrapper结果独立，原八框 /Progress pending /Status /Blocked by、23未开始和40/56（主线36/48）保持。

2026-10-27 timing-only v4补测经实际双审PASS，Spec明确原AC2可单独勾选：新root43473→首次有效visible44910为1437ms≤5秒，独立old-loss43171；1314 samples /相邻loop-start最大149ms不约束最后body，1437包含1403.6011ms新epoch验证、first_visible_sample_after_verification=true，不冒称精确render /持续25ms或用内部日志508ms替代。58文件manifest `7EA437F28836C16FE5B75818E4CC6DBC084024A2299B4F66B6A6305D61784B10`、用户一次重启恢复 /继续更新、原handle exit0及保全见[计时恢复收据](../evidence/22-b618-timed-recovery.md)。仅勾AC2；其余七框 /Progress pending /Status /Blocked by、23未开始和40/56（主线36/48）保持。旧0F8BAB未建立时序与v3拒绝不回填，产品 /source /正式ZIP未变。

2026-10-27 StageB因两项observer假设中止：合法多maintenance run被single-run拒、真实Auto被误要求Manual，path假设已被probe否定；collection /health /fixture未执行，状态NOT_EXECUTED_OBSERVER_ABORT。确切包安装exit0、主普通Exit0及唯一第二UAC卸载exit0，cleanup-only真实Stopped /每file5225 /5222ms稳定但not_idle0 /run-request null，19settings /history-Run保全与最终absence齐备，无清理义务。172文件manifest `53726F276CE899B9C47F78E3DE6F2AD9B055D6E5C24AEC4E9C9D0CE4077F0E2B`及实际双审只接受该失败 /清理链，见[中止与恢复收据](../evidence/22-b618-stageB-aborted-and-restored.md)。既有AC2 /其余七框 /Progress pending /Status /Blocked by、23与40/56（主线36/48）不变；未来v3仅离线修operator，不回填实际结果。

2026-10-27后续StageB v3只取得限定采集 /TCP4互补7737B/s及transport完成事实，capture_verified=false /service native proof false-null保留；用户报告布局错乱，完整StageB /AC3未通过，UDP4 /TCP6 /UDP6 /Today未尝试。277文件manifest `3B80F244C7F9A82AED0C11F2B303E1948E6E2AF46D3C1910E956DF922EE5F0FD`及实际双审接受部分事实和完整清理链：main原handle exit0→同CIM/run实际Idle0、历史5239 /5233ms稳定→唯一UAC2卸载exit0 /SCM1060 /fixedgone→19settings恢复及历史保留，无清理义务；见[部分结果、布局失败与恢复收据](../evidence/22-b618-stageB-partial-layout-and-restored.md)。冻结后“初始正常、未知点击后重叠且离开悬停仍持续”的反馈另列，不回填或先判root cause。只保留既有AC2checked，其余七框 /Progress pending /Status /Blocked by、23和40/56（主线36/48）不变，产品 /source /正式ZIP未改。

2026-10-27布局最小修复候选1a06a0a经source双审PASS0后精确cherry-pick为82c403d；完成child layout后统一repaint、保留unchanged cache，私有GDI RED3888 stale ROI→最终自包含ROI0 /static paint0 /resources released，full-client0仅diagnostic。现有pipeline一次生成新正式ZIP BuildID `0.1.0-82c403d6ec19-1793163600085`、35,394,270B /SHA256 `3639CF06F1D6902FC1F124936198E8E63404178876FAA68A20D4604598390D96`，receipt7A53CDD… /12files /binary_launch_performed=false及artifact双审PASS0，见[源码修复与新包收据](../evidence/22-process-details-layout-code-and-static-package.md)。没有新live /DWM /package运行接受或full suite，先前StageB布局失败保留原结论；仅既有AC2checked /其余七框 /Progress pending /Status /Blocked by、23未始及40/56（主线36/48）保持，后续实际窗口另协调。

2026-11-05：82c正式ZIP取得TCP4/UDP4速率、Top5、连接协议/端口的限定可见性结果，随后复现周期性 network attribution Interrupted，完整StageB仍未通过。独立诊断保存选中回环时6条范围外LAN mDNS接收的拒绝记录与同期拓扑；两次窗口均已完成原handle退出、实际Idle0/历史稳定、授权卸载及19settings恢复。针对范围过滤顺序的最小回归在原源码RED，修复后26项针对性测试及严格Clippy/fmt通过；见[范围修复与保留的实际结果](../evidence/22-loopback-attribution-scope-fix.md)。源码双轴复核和新ZIP实测继续进行，原七个未勾选AC、Progress pending、Status/依赖、23及40/56（主线36/48）保持。

2026-11-05后续：c95d04c经source Spec/Standards各PASS0后ff-only合流，既有pipeline一次生成新正式静态ZIP；BuildID `0.1.0-c95d04c8de30-1793873275185`、ZIP35,433,019B/SHA6969DA1F…260D4403、receipt257853C2…64F92E及12文件/符号/静态CRT/编译权威身份均经Artifact双轴PASS0，详见[当前包收据](../evidence/22-c95-static-package.md)。binary_launch_performed=false；新窗口将核验回环采样连续性和四组合，原失败不回填。原七个未勾选AC/Progress pending/Status/依赖、23及40/56（主线36/48）保持，无遗留清理。

用户随后报告打开后的主窗口/设置窗口仅数字文字偶发闪烁，以及详情页以外字体像素化。隔离原生回归先抓到未分配字体的实际位图控件和状态EDIT文字消失，再分别修正系统消息字体与缓冲刷新；27项不同界面测试、生产严格Clippy和fixture Clippy all/pedantic通过。字体句柄重复应用保持一致，窗口销毁后GetObjectW无法再读取字体描述；状态背景与文字同时核验，见[字体与状态刷新记录](../evidence/22-native-ui-font-refresh.md)。当前源码复核、正式包和实际可视观察待完成；上轮清理已闭合，原验收框/Progress及计数保持。

