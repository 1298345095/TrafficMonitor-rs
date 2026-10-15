# 17 宿主历史流量验证（2026-10-15）

实现分支 `codex/ticket-17-history` 起点 `ee4663b`；实现提交 `353cb5b`、`39565cf`；最终验证包含集成分支 `0487d42`（07 崩溃材料），合并提交 `128970f`。

## 实际数据与归属

- 普通权限桌面进程的 `MonitorWorker` 每次调用 `BaseMonitor::observe` 后，将精确、已验证的 `measured_traffic` 写入历史，再发布可覆盖的显示快照。UI 轮询、绘制、历史窗口的可见性均不控制累计。原有无历史 `start()` 用于 CLI 采样探针；桌面使用 `start_with_history`。
- 文件为当前用户 `%LOCALAPPDATA%/TrafficMonitor-rs/host-traffic.json`。格式 `version=1`、`unit=bytes`、`date_semantics=interval-end-local-date`，`native_days` 的每行有 ISO 本地日期、`upload_bytes`、`download_bytes`；合计是两者之和。数值保持整数原始字节，不从浮点速率反算。
- 有效采样区间全部归入**区间结束时观察到的本地日期**。跨午夜按这一采样粒度归属，不按比例假设区间内的传输分布。系统日期回退会继续累计到对应已有日期；不生成中间日期或缺失区间数据。
- 首次采样、选择变化、有效接口集合变化、计数器回退、显式 reset、电源恢复、超过 5 秒或倒退/零时长采样均不会将旧累计值记为新增；下一个有效区间才恢复累计。单次观察的序号防止重复交付再次累计。应用重启只加载保存行，新采样仍从新基线开始。
- 写入同目录临时文件并 `sync_all` 后替换历史文件。失败保留内存中的待保存增量和原文件，下次采样重试，重试不会重新累计同一观察。读取或格式错误直接禁止写该历史文件，保留原内容，提示检查后重启；错误包含具体路径并经 `host_history` 的 load/save 事件进入桌面结构化日志。失败提示明确说明尚在内存，不显示保存成功。
- 旧数据导入（18）和高级浏览（31）没有实现。新文件只保存 Rust 原生采样；未来导入应独立保存来源贡献，旧版总量未知方向数据不能伪造为下载。

## 原生入口

任务栏/托盘右键菜单“历史流量”（40500）打开一个普通 Win32 report ListView（1600）；列为本地日期、上传 B、下载 B、合计 B。状态控件 1601 显示文件位置和具体失败/重试说明。关闭该窗口隐藏视图；后台采样与保存继续。07 的主界面“运行与崩溃材料”按钮得到保留。

## 公开边界验证

`tests/host_history.rs`（7 项）通过真实 `BaseMonitor`、`HistoryRecorder`、`MonitorWorker`，不模拟内部方法：

1. 已知累计值产生上传 70 B / 下载 400 B；重复读取同一观察不增加；重新打开记录恢复同值；新监控基线 90000/80000 不加入历史，下一有效区间仅加入 20/5 B。
2. 重置、选择切换、显式 resume reset 和 17 秒中断序列仅累计有效新增：下载 200 B、上传 58 B。
3. 跨午夜后日期得到下载 200 B / 上传 30 B；日期回退追加到旧日，使旧日为下载 107 B / 上传 22 B。没有生成缺失日期或中断字节。
4. 损坏文件读取失败包含文件名，字节保持原样；以目标目录制造真实保存失败，移除阻碍后重试，持久化合计仍为 150 B。
5. 为 30 提供独立于选择的每接口本次应用总量：选择变化保留累计，reset 和长间断不加入旧值；公开序列结果为下载 160 B / 上传 33 B。
6. 真实采样 worker 运行 2.3 秒，不轮询任何显示快照，也不创建视图；停止后可重新加载已保存日期行。没有发起额外网络传输。
7. 损坏文件经真实 worker 启动后，UI 状态含可定位路径和重启修复建议，诊断事件为 load failed，原文件保持不变。

`tests/history_window.rs`（1 项）在子进程创建**私有、不可见 desktop**，不切换用户输入 desktop、不接触真实任务栏。真实 common-control ListView 显示一行；WM_CLOSE 后不可见；隐藏期间经公开 recorder 加入 50 B；连续三次重开仍一行，读取原生“下载”单元格为 150 B。窗口生命周期和关闭/重开行为已实际执行。

## 检查结果

合并 `0487d42` 后执行并通过：

- `cargo fmt --check`
- `cargo check --all-targets`
- `cargo test --all-targets`：40 项通过；07 原有手动原生崩溃探针 1 项 ignored。
- `cargo clippy --all-targets -- -D warnings`

命令局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-17`，没有改全局配置。完整结果见同目录 `17-fmt.log`、`17-check.log`、`17-tests.log`、`17-clippy.log`；TDD 初始红灯为 `17-red.log`、`17-red-session.log`，分别确认缺少 history 边界和每接口精确累计边界。

本次没有休眠机器、改系统网络或 DPI、重启 Explorer、安装服务、启动原版程序或执行额外外网下载；实际系统休眠/物理网络切换仍由相应稳定性任务覆盖。

## 独立审查补正：保留实际 Windows 错误码

审查发现原先的路径包装只保留错误字符串，导致 `HistoryEvent` 和桌面结构化日志丢失了原始文件 I/O 的 `raw_os_error`。修复 `0945fa8` 在具体的 `HistoryFileError` 中保留路径与原始 `io::Error` source；load/save 事件携带从该原始错误取得的 `windows_error`，桌面日志直接透传该字段。格式错误没有对应 Windows 码，仍为 None。

新增公开 worker 行为测试使用两种真实文件错误：历史路径是目录导致读取失败；临时文件路径被目录占用导致保存失败。预期错误码由同一失败文件操作的 `fs` 错误读取，没有硬编码或伪造数值；两条事件同时验证具体历史路径及实际 OS 码，保存状态仍明确为失败。TDD 红灯记录 `17-error-code-red.log`。

合并最新集成 `23672f4`（包含 `53384443` 与 03）为 `9b5d20a`，保留 `reconcile_taskbar` 和 `refresh_history` 两方法。必要检查通过：`cargo fmt --check`、`cargo check --all-targets`、8 项 `host_history` + 1 项原生 `history_window`、`cargo clippy --all-targets -- -D warnings`。结果见 `17-error-code-{fmt,check,tests,clippy}.log`。没有重复外网传输或实机恢复操作。
