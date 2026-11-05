# c95 回环归属修复：当前正式静态包

源码 `c95d04c8de30718cc813ed42006e952fa0211840` 已经独立规格/规范双轴复核，各0项问题，并从97f1b57精确ff-only合流。修复与26项针对性验证见[范围修复收据](22-loopback-attribution-scope-fix.md)。本次保持19行归属模块改动及回归/证据文档，无依赖、FFI、界面或协议格式变化。

既有package流水线仅执行一次，exit0，clean c95源码，incremental=1/jobs2/fixed E:target49，静态CRT/x64MSVC/优化release。输出和日志均在target之外。

- BuildID：`0.1.0-c95d04c8de30-1793873275185`。
- [ZIP](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-c95d04c-20261105-run01/TrafficMonitor-rs-0.1.0-c95d04c8de30-1793873275185-windows-x64.zip)：35,433,019B，SHA256 `6969DA1FBC095518D1939DAD58DF72D54A792A96DBBC34277ECCC72F260D4403`。
- [Receipt](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-c95d04c-20261105-run01/receipt.json)：SHA256 `257853C2D2D3D15E4356109DE77EB61368F264C1BFECCB044DC6968AFA64F92E`。
- [新鲜解压](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-c95d04c-20261105-run01/clean-extraction)：12文件验证通过，`binary_launch_performed=false`。

| 角色 | EXE SHA256 | EXE/PDB GUID，age |
| --- | --- | --- |
| desktop | `C6E9CDBCFE1A066C064F0359ABB3715B1A89A1DE8142B588F95E0A2ED04C5694` | `{078ED574-E5EB-41ED-9F83-7DBC8D3E08F2}`，1 |
| service | `9F63F9731B38D4E2860DFA3D4EFFD302D5F08E6ABC40D07F9F138C2C91EF9A11` | `{58884812-397A-4061-A1F8-112F1F00746C}`，1 |

独立Artifact Spec/Standards各PASS0。ZIP/staging/fresh extraction/receipt的12文件逐项字节一致；编译消息确认两个EXE本轮重新编译、非test、根包BuildID唯一且双EXE含正确字节；source commit/tree/clean与PACKAGE一致，双导入表无开发运行库依赖。role manifest/CodeView/PDBsummary/GUID-age一致。审查记录位于外部 `ticket22-attribution-fix-20261105/artifact-reviews.md`。

旧82c运行结果和完整清理保留原身份。此c95包运行验收尚待新窗口；先前用户确认的布局行为继续作为82c的限定人证。新包将检查四协议/地址族、Top5及回环采样连续性，保留原19设置/历史/Run恢复边界。未启动本包GUI/服务，也未安排新的UAC；当前无遗留清理。

22仍仅AC2勾选，其余七项、Progress pending、23未开始及40/56（原主线36/48）保持。源码工作区保留clean c95供构建身份复查；本收据及指针的后续文档提交独立于编译source。
