# 45 流量与内存提醒验收

2026-10-15；工作树 `ticket-45-notifications/TrafficMonitor-rs`，分支 `codex/ticket-45-notifications`，起点 `07bb94b6451838061616e178a4f62a52982a6341`。使用 implement-spec、tdd、rust-router、unsafe-checker；TDD seam 为规格已认可的用户数据设置、有效监控快照及桌面设置公开行为。

## Lite 基准与设置

固定基准 `E:/RIIR/TrafficMonitor` commit `930f17533d6098989ebad62f210aa97d75ef174b`：

- `TrafficMonitor.cpp:147–151`：`notify_tip.traffic_tip_enable=false`、`traffic_tip_value=200`、`traffic_tip_unit=0`、`memory_usage_tip_enable=false`、`memory_tip_value=80`。
- `GeneralSettingsDlg.cpp:328–336`：流量 1–32767，MB/GB（unit 0/1）；内存 1–100%。
- `TrafficMonitorDlg.cpp:1776–1799,1826–1843`：达到阈值（`>=`）并从阈值下跨入时通知；MB=`1024²`，GB=`1024³` 字节；流量为今日上传与下载合计。

原生“流量与内存提醒”窗口由任务栏/托盘共用菜单进入；控件 2000–2005，命令 40900/40901。设置保存于独立用户目录 `notifications.json`，格式版本 1。无效输入不应用也不覆盖已有文件，读取失败保留文件、使用默认关闭配置并给出状态及结构化诊断。

## 提醒规则与数据来源

- 首个有效值达到或超过阈值时提醒一次；持续超限不重复。只有有效值降到阈值以下才重新允许该提醒。
- `None` 今日累计、内存不可用、内存总量零或使用量超过总量均不触发也不解除已触发状态。
- 本地日期变化仅重置今日流量提醒。没有当日历史行且历史可用时视为有效 0；历史加载/保存失败期间按不可用处理，恢复后再判断。
- 关闭某提醒立即停止该提醒；修改该提醒的开关/阈值/单位后重新判断，保存完全相同配置不会重新弹出。重启保留设置，首次有效超限值可再提醒一次；不跨运行持久化“已经提醒”标记。
- 每个 UI 刷新只读 `MonitorWorker::history_snapshot()`，当天行的 `DailyTraffic::total_bytes()`；未另建历史或重算累计。任务 18 的方向未知旧总量也通过相同方法计入。
- 内存来自 `MemoryReading::Available`，以整数使用率判断，使用 `u128` 中间值避免乘法溢出。通知注明百分比/阈值，流量通知同时给出精确字节与阈值的 MB/GB 换算。
- OS 提交通过现有托盘 icon 的 `NIF_INFO`，不创建阻塞对话框；点击气泡恢复主窗。提交失败记录 `notifications/tray_notification/failed`，保留 Shell 实际给出的 Windows code；API 未给出错误码时明确记录，不复用陈旧 last-error。失败不会停止采样或每个采样重试。

## 自动验证

- [45-red.log](45-red.log)：新增公开行为测试首先因尚未导出 `notifications` 而失败；[45-green.log](45-green.log) 首个恢复/持续/不可用行为转绿。
- [45-tests.log](45-tests.log)：首次达到、持续超限、真实恢复再次达到、日期切换、不可用、disable/enable、无效内存、相同设置不重弹、配置重启/导入接口和阈值/单位四项测试通过。
- [45-ui-tests.log](45-ui-tests.log)：独立子进程、不可见私有 desktop 上驱动实际原生控件，验证保存并立即应用、关闭/重开不重复、非法值不覆盖及关闭提醒后无通知；还验证不存在的 tray icon 返回失败。
- [45-all-tests.log](45-all-tests.log)：既有全 tests 通过（所有 taskbar tests 使用 fixture/private desktop，更新检查只用本地 fixture/loopback；未触发外网测试）。
- [45-clippy.log](45-clippy.log)：`cargo clippy --all-targets -- -D warnings` 通过；`cargo fmt` 通过。
- 构建目录固定 `E:/RIIR/TrafficMonitor-rs-notes/build-45`，未安装服务、重启 Explorer 或更改 DPI。

## 一次受控本地 OS 通知

父代理预约并授权独占 live 时段后，运行 `cargo run --example notification_probe -- --visible-local-test`，仅注册独立临时 icon，不读取真实用户配置/历史，不创建主程序和任务栏，不改变 Windows 通知策略。

[45-notification-live.log](45-notification-live.log)：唯一一条标题“TrafficMonitor-rs 测试提醒”，`submission=Ok(())`；回调 `1026=NIN_BALLOONSHOW`，随后 `1028=NIN_BALLOONTIMEOUT`；`icon_removed=true`，进程 exit 0。这证明 Shell 接受并报告展示/超时，不能代替用户肉眼确认。没有强制关闭免打扰或变更策略；测试结束释放 live 时段。

## 任务 16 后续配置导入边界

`NotificationSettings` 公共字段沿用 Lite 的五个原键名；`TrafficUnit::{Mb,Gb}` 对应 0/1，`validate()` 验证 Lite 范围，`save(root)` 写独立格式，`NotificationEngine::apply_settings(settings)` 立即应用且仅重置被改变的提醒。16 的解析器可构造同一值并调用这些方法，无需第二份提醒配置或历史；本票不提前实现 INI 导入。

## 集成检查

实现提交 `1e87032`，先以 `fe858e6` 合入网络详情集成 `18997ed`，再以 `d731474` 合入显示设置集成 `fc92b2b`。主窗口接线冲突全部保留双方意图：显示设置、网络详情、历史和提醒各自入口及 modeless 导航均保留。未改任务 18 的历史写入/合并代码。

合后 [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/45-integration-fmt.log)、[check](45-integration-check.log)、[全 tests](45-integration-tests.log)、[严格 Clippy](45-integration-clippy.log) 均 exit 0；`git diff --check` 通过。可见通知证据复用此前一次，不重复通知；后续验证全为不可见/fixture/loopback。独立 merger 仍负责候选复核与最终合入。

## 独立审查与最终合入（2026-10-15）

- 固定范围 `fc92b2bb29cc4da9ac94cceff0885b278b683c36...217f6302687bce56908aeb6dc6da897939322920`；规范与需求分别由独立审查者只读核对，均为 0 项发现。复核固定 Lite 的默认值、阈值范围、`>=`、MB/GB 二进制单位，以及日期/恢复/不可用/重复提醒规则、设置保存加载、后续 16 导入应用边界和托盘诊断接线。
- `--no-ff` 合并为 `238aa0f163dca37ca60503d077fcfaf6aa5d915e`，未改动候选实现。合后 `cargo fmt --all -- --check`、`cargo check --all-targets`、`cargo test --all-targets`、`cargo clippy --all-targets -- -D warnings` 均 exit 0；61 个测试通过，1 个既有 crash 子进程入口保持 ignored。独立日志为 [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/45-merger-fmt.log)、[check](45-merger-check.log)、[tests](45-merger-tests.log)、[Clippy](45-merger-clippy.log)。Cargo 构建目录仅通过进程局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` 指定。
- 新增原生窗口测试在独立子进程创建私有 desktop 并设置该线程 desktop，不调用 `SwitchDesktop`；设置均写临时 store，未污染日常提醒设置。独立复核没有启动实际桌面/任务栏程序或发送通知。此前唯一一次受控通知的 Shell 接受、展示/超时回调和清理证据继续有效；不把它扩大为肉眼确认或通知策略保证。
