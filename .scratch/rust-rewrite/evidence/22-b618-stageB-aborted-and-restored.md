# 22：b618 StageB观察器中止与完整清理

2026-10-27本地日期。本轮 **NOT_EXECUTED_OBSERVER_ABORT**：接受两次已授权UAC对应的安装 / 卸载exit0、主程序普通正常Exit0及保全完成事实；未启用collection、未执行health / fixture或四协议产品验证，不给采集、Idle0或feature PASS。22仍pending，只有既有AC2 checked，其余七框 / Status / Blocked by、23及40/56（原主线36/48）保持。

[实际冻结manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-aborted-live-evidence-20261027.json) SHA256 `53726F276CE899B9C47F78E3DE6F2AD9B055D6E5C24AEC4E9C9D0CE4077F0E2B`，172份文件长度/hash均核匹配；[冻结结果](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-aborted-result-20261027.md) SHA256 `9F9EA52A1D7DA4EA6083CE74A490E2CB4FBA19D92314A0F7414D8E8CB6AF98FA`。
[实际Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-aborted-live-spec-audit-53726F-20261027.md) SHA256 `490022C25005E4A5FDBC1F0797F384FFAF224CF270CE993F5E6358CC29D668ED`、[实际Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-aborted-live-standards-audit-53726F-20261027.md) SHA256 `0348C37CEBF57CAC6D1CECB991431E9E8D52E25868DF0B42623C06899A9B4FA8`均PASS，限定为失败记录准确、install / uninstall事实与清理链，无剩余清理阻断，不认证StageB采集接受。

实际仍为[已审b618正式包](22-current-static-package-preparation.md#2026-10-27后续b618当前正式静态包)，source `b618b2f571e55c0b02ac6b2115b1909d25892456`、BuildID `0.1.0-b618b2f571e5-1793128295145`，main D54B0EBA… / service C2BD060B…的完整hash由该包及本轮manifest绑定。ordinary Explorer / medium非提权、空参数 / 真实KnownFolder，同一原main生命周期由原handle保持到exit0；user_exit / normal_exit与`acceptance_verified=false`保留。原生身份和真实profile关联值只在外部证据保存。
[用户反馈](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-aborted-user-feedback-20261027.json) SHA256 `1D87DCD3AC136FFD4B84617FC8844438E0F8417DA152379BFD988E1144E0BE30`记录准确两次UAC Yes及托盘Exit；错误后没有自动重试、产品重启、额外提权或fixture。

## 两项observer错误

安装helper按确切包`--install`及cwd执行、原handle exit0。同一原生生命周期合法产生两个maintenance RunLogs，各有四条BuildID / process / run关联记录，来源为record_recovery_policy与record_maintenance；observer错误的single-run假设报`Ambiguous log run for retained process birth`，原worker-error保留，不能写成安装失败。
随后原Idle action报注册 / account / start-mode / hash不符。只读probe确认quoted fixed command、LocalSystem、C2BD hash和Administrators ownership / write ACL正确，path字符串完全一致，否定path-normalization假设。实际配置为产品既有 **Auto**，observer错误要求Manual；实际Stopped、无运行service进程。未修改startup-mode或登录Run，原idle worker-error保留。

## Cleanup-only成功与边界

独立cleanup supplement manifest SHA256 `58A5B8450716FD3207BA80DF9A31FC5CD03C6C913E91C33D9F773C030CF62085`经Spec / Standards PASS后派发，保持原packet / runtime绑定，仅适配每file多maintenance run及真实Auto；其他single-run、command / account / hash / ownership guard不变。fresh ordinary actor核真实Stopped / 无writer，两历史文件分别稳定5225 / 5222ms且presence / size / hash / mtime一致。receipt明确`not_idle0=true`、run / request为null、`acceptance_passed=false`，不伪造Idle0 / observed cycle或service health。
唯一第二次UAC以确切包`--uninstall`完成，原native birth / handle exit0于 `2026-10-28T01:58:04.0193944Z`；随后SCM1060、固定image不存在。原profile helper的after-exit SHA256 `2CF44642DCFD3F6237D2A9A12A3C9EF7B3D7145BCDAB3D0FF044BAE23FFF75B3`，history_errors[] / temporary_changes[]。
原已审Restore由当前Explorer的ordinary新actor完成，SETTINGS_RESTORED / changes[]；19项设置原presence / bytes及两份原备份相同。history / Run写入false，native合法增长、原import / session fences / 未知metadata保全，after / restore历史字节相同；没有profile / 整份history回滚或手工删除文件 / 服务。
冻结最终Main0 / fixture0 / SCM0 / fixed collector false / own Run absent，无owned GUI / service / helper或未完成清理义务。临时Auto服务已通过卸载移除；登录startup偏好从未应用。default / machine maintenance诊断与失败原件保留，日志事实不扩大成完整AC6。

原v2准备、两次actual observer错误及58A5 cleanup保持独立身份。未来v3只是离线修正两项已证operator问题，尚非新live结果，不回填本轮或宣称采集通过。产品 / source / 正式ZIP未改，无新product build / full suite、网络 / TUN / fault / logout / sleep / import。
本次merger仅读冻结材料并提交本收据及22短comment，无新native / profile / service / test / build或诊断审查环；所有非Markdown对象与前置f55025b及包source b618相同，原AC / Progress / Status / Blocked by、23与计数不变，`.gitignore` / ignored `.codegraph/`不动。
