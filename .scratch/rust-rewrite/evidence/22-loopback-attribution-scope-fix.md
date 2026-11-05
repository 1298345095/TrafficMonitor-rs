# 回环选择被局域网组播中断：源码修复

以 `97f1b579e74b8ceedf290ffcf4a8901cf2e67105` 为修复基线。选择结果仅含回环接口时，先排除端点明确属于非回环范围的流量，再处理网卡归属，使回环区间保留有效流量和排行。端点缺失、IPv4 映射回环地址尚未解析、已有采集缺口及其他网络选择，继续保留原有不可用判定。

## 实际触发输入

82c 正式 ZIP 的 TCP4、UDP4 界面可见性已观察；用户随后报告速率反复归零及 Top5 每隔几秒出现“采样中断”。25秒只读面板记录的83次读取中，8次读到 network attribution 错误。测试工具逐阶段上传/下载的发送节奏与归属中断分别记录。

另一次已授权诊断取得同一快照的完整拒绝记录与拓扑：选择/生效范围均为回环接口，6条指向 mDNS 组播地址的局域网 UDP 接收聚合记录因 `NoExactConnectedAddress` 被拒，遗漏计数均为0。原实现先尝试归属这些范围外记录，再把拒绝计数应用到整个回环区间。

诊断工具在初始 Interrupted 区间返回 exit1，数据写入私有 stderr；包装器的进程身份查询失败，完整 helper 身份未取得。这两个结果保留在实际证据中。该次诊断结束后，原主程序正常退出、同服务实际请求数归零、历史停写、第二次 UAC 卸载以及19项原设置恢复均已核验，历史数据与 Run 保留。当前无遗留清理。

外部完整诊断 manifest：`D3ABCC093CB0E68F0533D607C4AA9D29AE16CC4EF5A87AC499D44B3E65BE01B7`，203文件；原两协议部分结果 manifest：`33D36C62D4984E254B10E2D280273E01906EFFA96757A1A8228E541180EB4B5F`，328文件。原始进程/地址仅存于外部 notes，回归采用虚构 PID/LUID 与 RFC5737 地址，保留远端、组播、本机地址及选择范围的关系。

## 回归与检查

原生产源码未修改时，最小单条组播用例与 `select_snapshot → ProcessRanking` 连续区间用例均为 RED，后者在第2区间得到 Interrupted，而预期为 Available。连续纯回环对照及其他网络选择/不确定本地端点的控制组通过。记录：外部 `ticket22-attribution-fix-20261105/red.log`、`red-controls.log`。

修复后26项不同的针对性测试通过：network_protocols18、process_ranking7、process_connections_pipe1。随后完善测试输入的最小化及同地址族映射端点，再复验4项相关用例；这些复验计入原26项。严格 Clippy（lib与上述测试）、fmt及git diff --check通过。全程使用 target49 固定缓存与 incremental=1，未重跑全套测试。

复现命令（PowerShell）：

```powershell
$env:CARGO_INCREMENTAL = '1'
$env:CARGO_TARGET_DIR = 'E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target'
cargo test --locked --offline --test network_protocols loopback_
```

源码候选c95d04c的独立规格/规范复核各PASS0，已精确ff-only合流。新正式ZIP完成并通过独立Artifact双审，身份见[静态包收据](22-c95-static-package.md)；本包运行验收继续进行。既有82c布局人证和原失败记录保留；22仅原AC2已勾选，其余七项、Progress pending、23未开始与40/56（原主线36/48）保持。
