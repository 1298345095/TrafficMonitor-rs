# 22：b618 StageB有限TCP4结果、布局失败与恢复

2026-10-27本地日期。本轮接受限定的正常采集 / TCP4互补正速率、原handle正常退出及完整清理事实；用户可见布局失败，**StageB / AC3未完整通过**。22仍pending，只有既有AC2勾选，其余七框 / Status / Blocked by、23及40/56（原主线36/48）不变。

[实际manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-partial-layout-live-evidence-20261027.json) SHA256 `3B80F244C7F9A82AED0C11F2B303E1948E6E2AF46D3C1910E956DF922EE5F0FD`，277份文件长度/hash均核匹配；[冻结结果](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-partial-layout-result-20261027.md) SHA256 `1A2491F07EB87A066A459875B0E153B92BA1EB524B87050725931A8510F05EBA`。
[实际Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-partial-layout-spec-audit-3B80F2-20261027.md) SHA256 `A693A7F7967918644AC9A68734CC97C253A964B98942181E7144205487D4C07E`、[实际Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-partial-layout-standards-audit-3B80F2-20261027.md) SHA256 `B9F813E398E42C28B8628AFDB96DECDDD53AFB176E7794F59F0901175072E1AD`均PASS，限部分事实 / 失败准确性 / 清理，无剩余清理阻断，不认证整阶段或AC3。

产品仍为[已审b618正式包](22-current-static-package-preparation.md#2026-10-27后续b618当前正式静态包)，source `b618b2f571e55c0b02ac6b2115b1909d25892456`、BuildID `0.1.0-b618b2f571e5-1793128295145`，确切main / service hash由包及本轮manifest绑定。ordinary main身份、原handle及helper原生birth / image / parent / owner / session精确绑定；原始身份只保留外部，不复制到Git。
原ordinary service QUERY_LIMITED_INFORMATION实际Win32 error5 / health失败保留；已双审adapter SHA256 `FC47C18C3CB8EB0D97EC89B5216A214386AFF381D037B52FEEE4A67A77A71A1E`用正确SCM registration / hash / ACL、service name / session0、稳定CIM/DMTF微秒creation、同BuildID / run日志、sole main request及fresh UI samples替代。native service handle / 100ns birth / image / token-owner proof仍false/null；compatibility FILETIME仅CIM派生的log-window运算，不改称NativeHealthy或不间断Available。两次post-arm Health显示0.535 / 0.551s，旧panel-only诊断样本独立保留。

## TCP4与布局边界

仅TCP/IPv4开始，READY / bound ARMED在Start之前，client / peer保留精确原生lifetimes及reciprocal loopback关联。四份fresh panel samples的interval为0.522 / 0.539 / 0.532 / 0.529s；捕获client上传7737B/s和peer下载7737B/s，UI显示UTC秒与外部精确birth关联但不是100ns原生birth。它们不证明全部方向同时可见或ETW / payload精确相等。
helper自然完成32 rounds、应用payload上传2,097,152 / 下载1,048,576字节、同socket tail probe，两原handle均exit0；`capture_verified=false`保留。截图未绑定单个transfer interval，零当前速率不能确定原因；未取得用户对完整live-rate / connection / Top5的确认，UDP4 / TCP6 / UDP6 / Today历史查看未执行。
[冻结用户反馈](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageB-partial-layout-user-feedback-20261027.json) SHA256 `21A8CDDE37642E875ABB8B86BA268228AA5A2EC9E90B38D4C4D9875E106DD436`保留“没有，你看一下”“而且界面错乱了”。截图SHA256 `736AACAAEFF086B665903129E057AEDDDBAD037EB2BF6F577AE10164061FC2EE`显示overlapped / stale header controls/text；只读geometry记一份visible connection button且未报告control-rectangle overlap，这些是调查输入，不是root cause或重复HWND结论。
**冻结后补充反馈（不属于上述277文件freeze）：** 用户随后说明初始UI正常，某次未明确的点击后出现重叠，移开悬停后仍持续。该补充不能回填冻结证据或直接归因hover；后续隔离修复也不能倒填本轮通过。

## 原handle退出、Idle与清理

用户在request仍enabled时托盘Exit，原main handle exit0于 `2026-10-28T03:52:07.0273594Z`，user_exit / normal_exit一致。随后同CIM-epoch / 同run日志实际requests0 / session release / Idle0，host / process历史分别稳定5239 / 5233ms；Idle receipt SHA256 `A177222C07407D0501645657CDB3E2F7709F023C68080594F671FE7F4F069B4A`。这是限定ordinary CIM / log关联，不冒称native service handle证明，也没有新lease。
本轮准确两次授权UAC：安装确切包原handle exit0；唯一第二次以确切包`--uninstall`原handle exit0于 `2026-10-28T03:57:37.8832565Z`，随后SCM1060 / fixed image不存在。after snapshot SHA256 `BC57E0A81D84B54C26EA395280FEB42927CA206E5F58F6AAD890AB54A36951C5`，history_errors[]。
原已审Restore由当前Explorer的ordinary新actor完成：清除本轮新增、baseline原不存在的90B login-settings.json，details由178恢复原182B/hash；19项设置及备份均同baseline。operator history / Run写入false，native合法增长、原import / session fences / 未知metadata及全部日志保留，没有profile或整份history回滚。冻结最终Main0 / fixture0 / SCM0 / fixed false / own Run absent，无owned产品 / helper / service或剩余清理义务。

旧53726F / 172文件观察器中止独立保留，本轮operator / adapter / 原native拒绝 / 部分TCP4 / 布局失败各有独立身份。没有UDP / IPv6推论、fault / 网络 / TUN / login Run变更、logout或sleep；产品 / source / 正式ZIP未改，无新build / full suite。
本次merger仅核冻结材料并提交本收据及22短comment，无新native / user GUI / profile / service / test / build或新诊断审查环，未触作者独占target49；所有非Markdown对象与前置b2ecaae及包source b618一致，原AC / Progress / Status / Blocked by、23和计数均不变，`.gitignore` / ignored `.codegraph/`不动。
