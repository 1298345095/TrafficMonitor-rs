# 55: 进程详情与排行统一主题

**What to build:** 用户一次选择跟随系统、深色或浅色，使进程详情和排行同时采用该模式；保存和旧设置导入保持一致，数据、排序与交互不受主题变化影响。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)；[44：进程排行的完整交互](44-process-ranking-interactions.md)；[20：进程监控设置与历史导入](20-import-process-monitor-data.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** in-progress

**执行状态：** 2026-10-24 按用户既有先行编码例外认领，仅进入代码实施前沿：父11/44已resolved，20代码已独立双审并完成84 harness /336 passed /0 failed /7 ignored全gate后合流；正式20仍依19/10未完成。原Blocked by、六AC及ready-for-agent标签保持，31/55不增。后续由根创建独立managed worktree并指派作者；本次只有docs认领，尚无55实现或主题/用户配置操作。

## 验收条件

- [ ] 提供统一PNM主题选择，含跟随系统/深色/浅色，明确同时覆盖详情与排行；复用现原生界面，不仿旧内部类或引入跨窗口主题框架。
- [ ] 应用后已打开两窗立即反映同一模式，新开窗口一致；跟随系统响应主题变化，强制模式不被系统主题覆盖，文字/背景、选择/状态及连接信息保持可读，不改用户监控标签。
- [ ] 统一保存并在关闭重开/应用重启后恢复；刷新、排序、展开连接、历史范围切换及排行保持/隐藏不把主题回滚，主题变化不触发新采集或重复历史。
- [ ] 将已确认color_mode导入作用范围从现有排行扩展到详情，保护已有新版明确选择，旧0/1/2映射准确；旧值无效或无法应用时保留并说明，不重新读取/覆盖原版settings.json。
- [ ] 资源/窗口应用或保存失败呈现实际结果并保留可操作、可读的原生界面；不只更新设置文字就报告两窗已生效，也不要求修改系统主题设置来绕过强制模式。
- [ ] 以两窗同时打开、关闭后重开、三个模式/系统变化、长文本/既有DPI布局、导入保护及失败路径验证对比度和一致性，记录实际构建/环境并经独立Spec/Standards双审；不重开11/44、不复制其全部原验收矩阵。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-24：先行编码只复用已审父代码，见[20代码合流复核](../evidence/20-merger-review.md)及[本次组合收尾](../evidence/42-34-49-combined-merger-review.md)。原创建时pending记录由Git历史保留，20/19/10不因本票认领闭票；原六AC与依赖不扩展或删减。

2026-10-25 已确认Details英文status clipping的局部代码fix800f834经独立Spec/Standards PASS0后ff-only接受，见[代码收据](../evidence/20261025-fix55-status-layout-code-acceptance.md)。actual font/text按planned新宽度测高、保留52DIPminimum并移动后续row；private production HWND单次宽窄宽resize证明90px所需/旧78px RED→fit GREEN。author8native/fmt/strictClippy及root exactfull103harness535/0/7、normalmain/wrapperbuild0通过，merger未重跑。actual rebuilt-app尚未验证，不将旧restart-frame外观归因opacity或宣称full55完成；原AC/Progress/Blocked by/35/56（主线31/48）不变。
2026-10-25 已接受800f的[actual V4限定结果](../evidence/20261025-ticket55-status-800f-v4-actual-partial.md)：reviewed单次run mechanics/driver0、两normalexit0、preservation/DPI/inputpins通过。四阶段fullstatus原文一致，高90px/buttonsgap6；Lightopen/Darkopen/reopen第三行完整，实际支持measured布局修正。Darkrestart interval glyph仍缺、DarkreopenRankingClose blank，原因未知，不作height-clipping或opacity诊断；rawpending/humanfalse/整体visualPARTIAL保留，未补System/populated/full55矩阵。28raw/outer哈希已核，corefix不回退/不新增source；后续只读诊断，无进一步run。原AC/Progress/Blockedby/35/56（主线31/48）不变。
2026-10-25 [parent-paint代码9a5接受](../evidence/20261025-fix55-parent-paint-code-acceptance.md)：双审PASS0、ff-only，两runtime creation加WS_CLIPCHILDREN及existingprivatefixture extension。最终同PMv2合法parent-only repaint RED Details3479/16200、Close7740/7740→GREEN均0，七native/fmt/strictClippy通过，root normalmain/wrapperbuild0及frozen7files核准。旧535fullsuite仅800f，不当9a5exactfullgate；actual新app尚未验证，不把800fV4图像症状归因此顺序或宣称治愈。AC/Progress/Blockedby/35/56（主线31/48）不变；仅Git/hash/docs，无mergerbuild/test/nativequery。
2026-10-25 [9a5+corrected observer V5实际收据](../evidence/20261025-ticket55-parent-paint-v5-actual.md)：单次driver0/preservation/两normalExit0/cleanup通过，21inner及28raw/outer hashes核准。独立八图captured scope PASS：四Details完整三行含interval.，native四fulltext/90px/6pxgap/144DPI720DIP一致，四Ranking Close可读，无visible overlap或显著restart translucency。原rawpending/humanfalse保留；productstyle与observer均改变，不能隔离V4原因。只补forcedpalette/empty-data/readability/reopen/restart证据，不闭full55/System/populated/physicalmatrix/原父依赖；AC/Progress/Blockedby/35/56（主线31/48）不变，无新增gate或架构决定。本次仅docs，无重复Cargo/build/livequery。
