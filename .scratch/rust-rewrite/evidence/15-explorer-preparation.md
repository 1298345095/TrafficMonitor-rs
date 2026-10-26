# 15：Explorer上下文复测准备

2026-10-26（Singapore），未改 source `5a18145` /runtime `68c287b`、静态RC或产品代码 /构建。[首次真实登录失败](15-login-run01-context-mismatch.md)及08 /15原件保留；没有补造旧Explorer Run内容或确切历史私有Run根因。下述记录仅准备与单次只读baseline，不记后续run02结果、不完成15任何原AC。

[修正operator packet](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-packet-5a18145-20261026/manifest.json)已获独立[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-packet-spec-review-20261026.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-packet-standards-review-20261026.md)两轴PASS0，保存的默认ValidateOnly为FILE_AST_PINS_PASS，Run为128 UTF-16 units。实际context反馈GREEN：分别验证的Explorer21220直生writer28012 /reader26524 /cleanup28232、同SID /session2、medium非提权；独立reader读到同一非启动nonce，exact leaf清理后不存在。首次token helper的Win32 ERROR_BAD_LENGTH发生于registry mutation之前，失败原件仍保留；GREEN只证明修正dispatch跨过既有视图差异，不是登录验收。

根在双审后另明确执行**一次**[Explorer Baseline](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-baseline-5a18145-20261026-run01/Baseline.json)：operator23400实际parent Explorer21220、同SID /session2、medium非提权。实际普通LocalAppData应用根 /偏好 /两历史均不存在、own /legacy两个Run不存在、SCM Missing /fixed image不存在 /0 monitors；ActiveRequests /CollectionState为null，不能记Idle或稳定历史区间。仅external E:备份 /receipt写入，没有创建普通profile；旧cache数据不能充当普通profile备份。

[精确restore packet](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-restore-5a18145-20261026/manifest.json)另获独立[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-restore-spec-review-20261026.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-restore-standards-review-20261026.md)PASS0，默认FILE_AST_BINDINGS_PASS；**尚未执行restore**。它仅覆盖本次原本缺失分支：将来verified Explorer operator只允许exact128-unit own REG_SZ和89字节测试偏好（SHA256 `ECEF5191D18E83BA42B872915B1EBE00B70EC32D37BBC44A3B7BD678BDCEF72B`），先external typed /raw备份、复核，再移除own value /该偏好并读回缺失；状态不符即停止。保留普通根、新合法历史 /日志、cache、legacy /StartupApproved；collector Running /Idle不当作desktop writer，卸载另行处理。只提取已pin的token /Identity AST helper，不建通用restore框架。

`InspectMain`的Explorer-parent gate只用于手动broker准备启动；真实Run允许不同或已退出的parent，以bound image /lifetime /token、实际数据根与`login_launch=true`核验。后续使用已有语言无关capture_state /collection_request事实，避免旧English UI gate；六原AC及已保存证据的范围均保留。

准备完成时根已提出新的8–12分钟、两次UAC、一次真实注销 /登录、一次精确owned-main异常断连及恢复的时段问题，当时答复pending。**随后用户明确回复“现在可以复测”**，该具体时段已授权；本收据不预写任何后续launch /Run /偏好 /服务 /session动作或成功结果，实测应另记run02。15仍 **in-progress /六原AC未勾**，Status /Blocked by及 **36/56（主线32/48）**不变。

合并者仅核对保存文件：9个manifest member的size /SHA、7个feedback文件及12个restore input hash全部匹配，四份review均PASS0。关键SHA256：

| 保存文件 | SHA256 |
| --- | --- |
| operator manifest | `3CEE5FA91DAC127F313D629C6D657DA65F0846CDDBF496AFAFF9BDE7FBE709A9` |
| Explorer Baseline.json | `82E775442E7A3E2CD1CF847CF281529C58D813B686AAA7BBB0321DB62288DDAE` |
| typed Run backup | `89EC9DA5C12BA69E8F364EDF58F46E724100499723C124760FDB80BB955ED5A2` |
| restore manifest | `47D8370ECBBF74E9BED3CEEA4E9174BC7BE1293E173DCB7A2AACD1C04B8EBC56` |

本次canonical写入仅三处MD、保存hash与Git diff核对，无新query /operator /build /test /native /GUI /SCM /Run /网络或产品动作。
