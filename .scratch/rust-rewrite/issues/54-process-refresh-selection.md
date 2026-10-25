# 54: 进程数据刷新选择

**What to build:** 用户在原生进程监控设置选择100/250/500/1000ms刷新，实际进程区间数据和相关显示按选择更新，多个已有消费者不会因此丢失或重复累计同一区间。

**Blocked by:** [43：UDP 回退与采集方式切换](43-udp-fallback-mode-switching.md)；[20：进程监控设置与历史导入](20-import-process-monitor-data.md)；[11：实时进程详情表](11-realtime-process-details.md)；[12：任务栏进程显示与排行](12-process-taskbar-ranking.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** in-progress

**执行状态：** 2026-10-25依既有先行编码例外完成实现/修正双审，代码随受测b97d2ba合入canonical，根fmt/strict all-target Clippy/serial tests通过。正式43/20/10及实际发布interval/B/s/负载验收仍未完成，Progress为in-progress、原六AC未勾；Status/Blocked by保持。

## 验收条件

- [ ] 提供原生可修改的100/250/500/1000ms进程数据刷新选择和当前生效值；未存在用户选择时按固定PNM默认500ms，区分已导入/已有新版值；不混用基础监控刷新、详情纯重绘或hover交互周期。
- [ ] 应用后通过现两进程请求/发布链路实际改变进程数据完成区间/相关显示的更新节奏，速率采用真实字节和实际经过秒数（B/s及既有显示换算）；说明实际平滑窗口，不把原版约1秒注释当每档严格1秒，也不要求改变内核ETW事件产生频率。
- [ ] 共享采集及现有有界IPC消费能处理最快档与多个现有快照消费者：完整接纳区间先给history/ranking/details，再合并最新视图；不因较慢UI或原200ms轮询跳过已采完整区间、不重播同epoch/sequence，不通过每窗另采/另记历史实现。
- [ ] 独立保存、重开/重启和已确认refresh_ms导入可用，新版明确选择优先；对旧文件允许的100–2000ms与UI四档差异给出准确应用/保留状态，不能静默把“详情重绘已应用”冒充数据刷新已应用，旧原件不变。
- [ ] 无效输入、设置/IPC/保存失败及采集不可用有真实状态，不补造零值或虚假成功；改变刷新不削弱14 private-heartbeat健康判断、43源切换的epoch边界、19历史判重与退出释放资源，不因快速档新增常驻进程/无界队列。
- [ ] 用确定字节/时长的受控数据及现有私有边界验证四档、有效零/失败、较慢/多消费者、源切换、历史只累计一次、保存重开/导入保护，并在授权环境记录实际发布interval、B/s口径和采集负载；经独立Spec/Standards双审，未运行的真实协议/环境不写通过，不借旧性能宣传替代证据。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-25：43固定代码候选 `fbce4ca8ce85bb5ab215aae7fbc958bb2ca6435b` 的独立[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket43-spec-closure.md)及[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket43-standards-closure.md)均PASS；20已审代码及既有集成门禁保留，见[20代码合流复核](../evidence/20-merger-review.md)。依既有例外仅先编码54：UI四档100/250/500/1000ms必须贯通实际请求/发布区间及完整区间接纳、history/ranking/details判重，不能只改详情重绘周期。正式依赖及六AC仍未满足，不新增服务、网络、系统或当前桌面操作授权；受控实际发布/负载验收以后另协调。本次不延后当前批次组合门禁等待54，也不改当前31/55 resolved。

2026-10-25代码合流：随 `b97d2ba023121705fdefd4a70ce082fb7b5e8c32` ff-only进入canonical。原历史丢区间P2/预算helper P3修正及后续stale-projection P2各保留原报告、RED/GREEN和独立closure；临时batch sender在短锁外等待、Full前失效live view、admission后累计/sequence/epoch推进、原receipt/capture时钟及fresh-only健康语义均保持。根100目标485/0/7门禁和独立组合双审见[代码收据](../evidence/20261025-tray-refresh-peer-merger.md)。这不是四档实际发布/B/s/采集负载或SCM/ETW/TUN验收；正式父票及原六AC仍open、总数35/56不增。本次未重跑build/test或实机操作。

