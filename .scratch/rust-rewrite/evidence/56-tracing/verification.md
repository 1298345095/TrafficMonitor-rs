# 56 tracing 迁移 — 实施验证

本记录属于 2026-10-25 新迁移，不改写 06/07/08 的历史记录、冻结包或 raw 证据。起点为 `0bab05d6d85eadee8bcd150b4e676927bf881775`，独立工作树 `ticket56-tracing/TrafficMonitor-rs`，分支 `codex/ticket56-tracing`。精确候选源文件、锁文件及本次新日志的 SHA-256 由本目录 `manifest.json` 记录。

## 实现与组件

`Event/RunLog` 保留既有入口和业务语义，实际经过 per-instance tracing Dispatch → subscriber 动态过滤 → schema Layer → flexi_logger 原始同步 writer。没有全局初始化、异步队列、日志 worker 或另写的通用轮转器。crate 负责实际文件写入、重命名、轮转和本运行清理；应用仅保留兼容字段、严格完整行预算、角色跨运行所有权及 marker 策略。[运行契约及组件评估](../../../../docs/diagnostics.md)记录所评估组件的具体缺口和适配理由。

固定 tracing 0.1.44、tracing-subscriber 0.3.23、flexi_logger 0.31.8；关闭无关默认 feature。避免自动轮转吞错/按旧大小检查，使用显式 `rotate()` 与原始 `Write`/`flush`；真实 `FlexiLoggerError::OutputIo` 保留原生错误码。新 `Cargo.lock` 固定所有解析结果。已审计全部 28 个新增锁图包的 license/rust-version 元数据，其中 Windows 图新增 13 个包；均为 MIT 或 MIT/Apache-2.0，原始清单见 `dependency-audit-all-targets.json` 与 `dependency-audit-windows.json`。非 Windows 包只做元数据核对，不冒充目标编译。

## Red → Green

1. `retention_only_removes_recognized_run_files`：原始运行实现按角色前缀删除 `desktop-user-notes.log`，RED 为真实 `NotFound`。新目录策略只识别本应用运行/段文件，GREEN；最终测试同时检查历史格式段进入保留预算。
2. `tracing_write_and_flush_failures_reach_caller_and_keep_running_marker`：先加入测试故障请求但未将它接入 I/O 阶段，RED 明确为关键 record 错误地返回 `Ok(())`；接入同步 write/flush 错误 receipt 后 GREEN，原生 112 传回，后续正常退出被拒绝且 marker 保持 running。这里是 test-only 阶段注入，底层仍使用真实独立文件；不是物理磁盘耗尽/真实 Windows flush 故障实测。
3. `rotation_preserves_another_live_current_log_within_role_budget`：迁移初版复现旧实现的当前路径被另一个运行轮转清理，RED 为真实路径消失。最窄的进程内活跃路径目录保护后 GREEN；容量全被活跃运行占用时，新增运行显式失败且不替换 marker。未增加跨进程 share-lock/租约。

保留首次 RED 日志及后续失败/修正日志；未删除或覆盖原票证据。RED runtime 基线为已记录起点，迁移中间 RED 由上述明确阶段标识；最终源文件哈希另行固定，不把中间失败构建称为最终候选。

## 定向验证

最终日志以 `*-final*.log` 命名，详见 manifest：

- diagnostics 公开文件边界：10 项通过。关联字段/原生正负错误码、DEBUG 默认过滤及持久化、配置保存真实失败、4 KiB 严格完整行轮转、跨运行保留、1/2/3 文件预算、旧文件识别、无关文件保留、并发实例/角色隔离、旧运行退出不清新 marker、活跃文件保护和容量错误。
- diagnostics 私有单元 fixture：3 项通过。write/flush 注入及真实文件/marker 结果、无 receipt 不能确认正常退出、service/watchdog/maintenance 各自启动/退出日志和 marker。未把注入失败当作物理设备故障。
- 既有 machine-log fixture：1 项通过，无需桌面用户数据。
- 既有 crash_artifacts：6 项通过、1 个 probe 保持 ignored，由父测试在自有子进程启动。真实 panic、软件原生异常、dump 目标创建失败、材料保留/缺失/中断状态，以及 service run/build/log 关联；读者明确接受旧/新当前文件名。
- 既有 desktop_exit `menu_exit`：2 项通过，仅自有隐藏子进程的不可见私有 desktop，检查正常退出和真实 marker 写入失败。没有操作当前输入桌面、真实 Explorer 或托盘。
- `cargo fmt --check` 通过；选定 library/diagnostics/service/crash_artifacts/desktop_exit 严格 Clippy `-D warnings` 通过。
- 本机已安装 Rust 1.85.0，实际执行 `cargo +1.85.0 check --locked --lib --bins`；不是只依赖 crate MSRV 声明。全部使用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket41-target`，`CARGO_INCREMENTAL=0`、jobs=2；未安装工具链，未创建第二 target 或冻结 EXE/PDB 副本。

## 边界与待完成门禁

普通日志按事件同步写入并 flush，I/O 可阻塞；没有异步队列确认成功后再丢失关键事件的窗口。部分写入、flush、旋转或清理失败返回错误并使该 writer 停止确认后续事件；不将 flush 描述为断电持久性。正常退出只有在成功的退出 record 之后才更新 marker，Drop 不隐式成功退出。崩溃 worker 独立 manifest I/O 保留：故障线程可能持有/毒化普通 sink 锁，转储结果不能依赖它；原生回调本身不做 tracing/格式化/文件 I/O。

本次未执行实际 SCM/UAC/服务安装、当前输入桌面、SSH/Linux 接收端、路由/TUN/网络测试，未重新做 Windows 10/11 双系统实机、release 符号归档或发布。Windows x64 编译/私有 fixture 仅证明当前环境的已执行边界。独立 Spec/Standards 双审、合并根分支最新候选和根组合门禁由父任务负责；未完成前本票保持 in-progress，最后一项 AC 不以本记录替代。
