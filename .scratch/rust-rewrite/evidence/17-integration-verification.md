# 17 独立审查与集成验收（2026-10-15）

候选 `446f43153ae736794d09edf7800339801b5475be`，通过 `--no-ff` 合入 `codex/rust-rewrite`，合并提交 `1ab3c3894f4d185b4a4839734688657e7300002a`。集成基线为 `23672f4`，包含 07 崩溃材料与 03 任务栏恢复；候选已合入该基线，最终合并没有冲突。

## 规范轴

未发现硬性规范违规。原生 Win32 列表、普通权限桌面采样、当前用户独立历史文件与现行 ADR 一致。两个非阻断维护建议是：每接口会话累计和所选连接累计的有效区间判断有重复；worker 同时生成历史状态文案。此次没有扩做重构。

## 规格轴

核心累计路径通过独立只读复核：worker 在发布可覆盖显示快照之前消费精确有效字节；首次采样、重置、选择/有效接口变化、无效时长和中断不加入旧值。区间整体归入结束时本地日期，日期回退追加到对应已有日期，不伪造跨午夜比例。保存失败保留内存增量及已消费序号，重试不重复累计；读取失败保留原文件并停止该文件写入。列表关闭只隐藏窗口。

发现并修正一项诊断缺口：原路径包装丢失了系统错误码。实现提交 `0945fa8` 保留原始 `io::Error` source，`HistoryEvent.windows_error` 携带真实文件系统错误码，桌面日志透传；独立复核确认 load/save 两路径均已修正。新增公开 worker 测试分别通过目录读取失败、临时文件路径被目录占用导致保存失败，比较实际 `fs` 错误的 `raw_os_error` 并核验具体路径。

独立于选择的每 LUID 会话总量是为任务 30 提前提供的已协调依赖；接口沿用 `BaseSnapshot.interface_session_traffic`，最终候选未改变该契约。任务 05 后续更改真实采样周期时须保留 worker 内累计与 `start_with_history` 入口。

## 集成检查

在 root 的合并提交上通过：

- `cargo fmt --check`
- `cargo check --all-targets`
- `cargo test --all-targets`：47 项通过，0 失败；07 既有专用子进程崩溃探针 1 项 ignored。
- `cargo clippy --all-targets -- -D warnings`

命令局部使用 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`，未修改全局配置。结果见 `17-integration-{fmt,check,tests,clippy}.log`。原生窗口及任务栏测试使用私有不可见 desktop；没有操作实际任务栏、Explorer、DPI、系统网络、服务或额外发起网络传输。真实休眠和物理网络切换仍由任务 22 覆盖。
