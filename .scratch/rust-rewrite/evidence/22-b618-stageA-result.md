# 22：b618正式ZIP StageA限定结果

2026-10-27。接受本轮普通无服务启动、基础显示、一次用户手动Explorer重建后显示恢复 / 继续更新、正常退出与保全的限定事实；**恢复≤5秒为NOT_ESTABLISHED**。22仍pending、原八框未勾，23未开始，40/56（原主线36/48）不变。

[实际冻结manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-live-evidence-20261027.json) SHA256 `0F8BAB67E509C4D866BFA1B5C8AB8CFF2A494CE4A161FB8B21CEB7B742D132D5`，45份文件长度/hash均核匹配；[冻结结果](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-result-20261027.md) SHA256 `E45FEA7C825D00885E4AF4FF9E7D30CA78F618B8D5923F06CE34F8745DEBF842`。
[独立Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-live-spec-audit-0F8BAB-20261027.md) SHA256 `C00F3A26907111F5F5091BE69C3FABF6196D9FF3AF49AB46EC4800EF7C1F28E2`、[独立Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-live-standards-audit-0F8BAB-20261027.md) SHA256 `0DD6CF97555D3AB28534A78BDE65CBE1931820632F1276847E4F60D9EB78445F`，均PASS，范围仅上述结果 / 证据完整性 / 退出与保全，不认证整项恢复时限或整票。

实际为[本轮正式包](22-current-static-package-preparation.md#2026-10-27后续b618当前正式静态包)normal main，source `b618b2f571e55c0b02ac6b2115b1909d25892456`、BuildID `0.1.0-b618b2f571e5-1793128295145`、main SHA256 `D54B0EBA3D90591AD06DC8C850320D4E2DEAEC60B9D132B947D8165EFC988EF4`；空参数、真实KnownFolder、ordinary Explorer / medium非提权。原handle跨shell替换保持同一原生birth并确认exit0，完成时刻 `2026-10-27T20:51:42.5963020Z`。身份关联值只在外部证据保留，不复制到仓库。
[冻结用户反馈](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-user-feedback-20261027.json) SHA256 `E334D2E5F8B739AFDB3338F2C63BEF7949B092081E9FD873B3715200BC7FE86D`：用户确认基础正常，一次手动Explorer重启后任务栏显示恢复且指标继续更新，随后托盘Exit；没有追加重启或产品launch。旧255实际导入phase1与b618 devwrapper两模式人证独立保留，不换成此包的新结论。

## 五秒指标未建立

watch READY为 `20:47:52.8271093Z`，result文件写入时刻为 `20:49:53.738958Z`，结果RECOVERY_NOT_PASSED / timeout，66 samples、最大loop-start gap2317ms，三个转换节点均null。文件写入时间不是已保存的精确最后采样时刻。
新Explorer保存的native birth为 `20:50:09.4955970Z`，晚于该窗口；用户click time未知，缺少first-observed new-root→visible两端点，既不能判≤5秒PASS，也不能判产品恢复>5秒FAIL。默认日志的`since_unavailable=531ms`使用不同内部起点，不补作该时限证据。
[额外只读诊断](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-observer-timeout-diagnosis-20261027.md) SHA256 `1644DBBB95E996A5425D1A6885C11639877D841BDD2029DC73F0A95961BA1156` **不在上述45文件freeze内**。它说明采样hot path重复完整身份查询使名义25ms不等于实测频率；无逐call计时，不能归因各自耗时，慢采样也不替代“新epoch在窗口外”的时间事实。保留本轮不完整时序，不重标为产品故障或成功。

## 保全完成与剩余范围

恢复由当前新Explorer的ordinary子进程完成，SETTINGS_RESTORED、changes[]；19项设置与baseline原presence / bytes一致，没有声明或修改临时设置。native增长、原import / session fences及未知metadata语义保全，after-exit与restore历史hash相同；history / Run写入为false，没有整份历史回滚。冻结最终记录Main0 / SCM0 / fixed collector false / own Run absent，无运行中的owned产品或剩余清理义务。
[native-log markers](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-native-log-markers-20261027.json) SHA256 `56086511EF3FDF3BE5F60E496447A9A50044EB27E60D16BBC089956046ADF420`，由新Explorer的只读actor绑定同一20719B日志 / SHA256 `73B05B7EDB6BC9BCF35D68FE6707A1EEAD9DB4DA735820E433A0E9C70E44741E`；记录recovered、user_exit、detach `Ok(Restored)`及normal_exit。它不证明日志轮转、fault恢复或完整AC6。

本轮未做服务安装 / UAC / 导入 / 网络 / sleep / logout；其他原runtime要求继续待协调，恢复时限需新的具体观察窗口。merger只读冻结材料并提交本收据及22 comment两份Markdown，无新build / test / native / product / profile / service动作；非Markdown对象与前置803d82d及包source b618相同，原AC / Progress / Status / Blocked by、23和计数均保持，`.gitignore` / ignored `.codegraph/`不动。
