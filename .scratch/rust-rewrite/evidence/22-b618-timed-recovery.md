# 22：b618正式ZIP计时恢复补测

2026-10-27。独立Spec接受原22 **AC2单独通过**：本轮记录目标Windows / StartAllBack中first-observed新taskbar root→首次有效可见child为 **1437ms≤5000ms**，可勾该框。其余七框、Progress pending / Status / Blocked by、23未开始及40/56（原主线36/48）保持。

[实际冻结manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-live-evidence-20261027.json) SHA256 `7EA437F28836C16FE5B75818E4CC6DBC084024A2299B4F66B6A6305D61784B10`，58份文件长度/hash均核匹配；[冻结结果](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-result-20261027.md) SHA256 `728EB0995E2465D7FB02A0D6135296E8B6AE6EBB416B10CB33616485D8D7231A`。
[实际Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-live-spec-audit-7EA437-20261027.md) SHA256 `57036147F366FD8D0B09FF4E5563623C305728C497C363DEC30946ECD81ECECE`明确AC2 PASS；[实际Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-live-standards-audit-7EA437-20261027.md) SHA256 `DCE084B9F27FF5CA3ED4B5DD20712A55E76642E4A2572BA45CDA6E39B6DC9353` PASS、零actionable发现 / 清理阻断。

实际正式包仍为source `b618b2f571e55c0b02ac6b2115b1909d25892456`、BuildID `0.1.0-b618b2f571e5-1793128295145`、main SHA256 `D54B0EBA3D90591AD06DC8C850320D4E2DEAEC60B9D132B947D8165EFC988EF4`；环境Windows10.0.26200 / SAB3.9.27 classic / DPI144。ordinary Explorer / medium非提权、空参数、真实KnownFolder，同一原main及原native handle贯穿shell替换，未改成main重启。原生身份关联值只保留外部，不复制到仓库。
[用户反馈](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-user-feedback-20261027.json) SHA256 `475733F58B5C053295603137D6E94CE5529764D7B1C46C5F5B8B958574B159BC`：用户在READY后手动Explorer重启一次，确认任务栏自动恢复、指标继续更新，随后托盘Exit；本轮仅timing补测，没有额外基本检查暂停。

## 指标及采样边界

独立monotonic节点为old identity gone43171ms / new root first observed43473ms / first valid visible44910ms，`44910−43473=1437ms`。302ms旧消失→root、1739ms旧消失→visible只作诊断，不增加验收门槛；该指标不是精确OS创建或render时刻。
旧身份消失有独立原process退出 / 旧HWND消失证据。recovered及current-confirmed场景仍绑定原main，只有一个有效可见owned child、正尺寸、在parent内、button / view邻接且无clipping，没有以新main或重复child替代恢复。
1314 samples、最大相邻loop-start gap149ms **不界定最后一次body**：新epoch完整验证耗时1403.6011ms，成功后没有下一loop start；验证前未见raw visible candidate，`first_visible_sample_after_verification=true`。因此1437ms包含该observer验证区间，不能声称持续25ms采样或精确产品render latency；两次完整epoch验证保留原记录。
默认日志的`since_unavailable=508ms`用另一内部时钟，不代替本轮1437ms；历史stable-query RED / GREEN也不改标本轮实际main结果。

## 正常退出与保全

原handle确认同一main exit0，完成时刻 `2026-10-27T21:50:57.9324295Z`。恢复使用当前新Explorer的ordinary新actor，SETTINGS_RESTORED / changes[] / temporary changes[]；19项设置及两份原备份与baseline一致。history / Run写入false，native增长、原import / session fences及未知语义保全，清理期间历史hash不变，没有整份历史回滚。冻结最终Main0 / SCM0 / fixed collector false / own Run absent，无剩余清理义务。
[native-log markers](E:/RIIR/TrafficMonitor-rs-notes/ticket22-b618-stageA-v4-native-log-markers-20261027.json) SHA256 `86858090AA6267918A3F60888A428817489DEF031F1AF7E090EFD8FF6F572E07`，新Explorer只读actor绑定18630B默认日志 / SHA256 `01DD878B1091AC55FC285E103162D459C55250CEAA235D6653EE0D8F8194116D`，同main / run / build，含recovered、user_exit、detach `Ok(Restored)`和normal_exit；不扩为整项diagnostics接受。

旧[0F8BAB / 45文件轮次](22-b618-stageA-result.md)继续为NOT_ESTABLISHED，v3边界拒绝原件也保留。v3→v4仅外部observer性能与三行边界修正，未改产品 / source / 正式ZIP，没有新build或full suite；本轮用自己的独立实际时序支持AC2，不回填旧结果。
服务 / 生命周期、网络 / sleep / diagnostics等其余原要求仍待后续具体窗口，23未开始。merger仅读冻结材料并提交本收据 / 22 comment及AC2勾选，无其他native / live / profile / service动作或新审查环；所有非Markdown对象与前置0f48d07及包source b618一致，`.gitignore` / ignored `.codegraph/`不动。
