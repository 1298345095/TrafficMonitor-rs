# 31 历史完整浏览实现验证

日期：2026-10-15。实现工作树 `ticket-31-history-browser/TrafficMonitor-rs`，分支 `codex/ticket-31-history-browser`。起点为集成提交 `07bb94b`；已合入 18 的共享历史接口及集成提交 `f4d69d4`。提交 `01b46a7` 上完成最终代码检查；本记录随后作为文档提交保存。

## 固定基准与交付行为

直接读取 `E:/RIIR/TrafficMonitor` 的固定提交 `930f17533d6098989ebad62f210aa97d75ef174b`：`HistoryTrafficDlg.cpp` 的列表/日历切换与 resize；`HistoryTrafficListDlg.cpp` 的日、周、月、季、年汇总及 mixed 记录；`HistoryTrafficCalendarDlg.cpp` 的月份选择、周首日、月合计和日期数据；`CommonData.cpp` / `CalendarHelper.cpp` 的日历语义。

- 保留托盘/任务栏历史入口 `40500`、列表 `1600`、状态 `1601`。新增控件为 `1900+`，操作为 `40800+`。
- 列表提供日/周/月/季/年分组；首尾均包含的本地日期范围查询；点击日期、上传、下载、合计列头排序。
- 原生月历可选择月份和日期；右侧逐日显示该月所有日期，左侧显示所选日，底部显示同月汇总。空日期显示“无记录”，不会创建历史记录。周日/周一首日可切换。
- 各视图使用统一 B/KiB/MiB/GiB 单位。周按所选首日划分，并在每个日历年的 1 月 1 日重新编号；不标成 ISO 周。
- `DailyTraffic::total_bytes()` 包括 18 提供的 `unknown_direction_bytes`；任一汇总含未知方向贡献时，上下行显示“未知”，合计仍精确显示。
- 查询只读取 17/18 的快照，不打开第二个历史写入器，不另存累计。`history-view.json` 仅保存列表/日历、分组、排序、单位及周首日，使用用户目录。
- 单独后台查询线程合并过期请求，结果按 generation 丢弃过期视图。原生列表每页最多 366 项，前后页可操作，新增采样不强制跳回第一页。
- 最小窗口尺寸及 resize 布局保持月历、日期详情、表格与分页控件分离；月历尺寸使用原生控件的最小需要尺寸。
- 日期输入错误在监控刷新时保持可见；设置读写失败显示文件路径，并向桌面运行日志保留真实 Windows 错误码。

## Red → green 证据

原始命令日志位于 `E:/RIIR/TrafficMonitor-rs-notes/`，未提交机器本地构建日志。

1. `31-red.log`：公开 `history_browser` 接口尚不存在，跨年范围一致性测试失败；实现同源查询后 `31-green.log` 通过。
2. `31-native-red.log`：原生窗口缺少视图选择控件 `1900`；完整浏览窗口实现后通过。
3. `31-range-red.log`：监控刷新会清掉错误范围提示；保留查询错误并使旧结果失效后通过。
4. `31-sort-red.log`：日历没有统一排序结果接口；实现后列表与月历按总量排序一致。
5. `31-import-red.log`：旧总量方向被显示为 `Some(0)`；采用 `directional_complete()` 后所有分组及月历均显示未知方向。
6. `31-resize-red.log`：最小窗口中日期详情覆盖分页区；采用原生月历所需尺寸并重新布局后通过。

## 最终自动与原生验证

全部使用临时数据目录；原版数据、当前用户实际历史及实际设置未修改。原生窗口测试在专用子进程的不可见 private desktop 上创建真实 Win32 控件，未切换用户输入桌面，未启动实际任务栏程序，也未重启 Explorer、改变 DPI、安装服务或请求外网流量。

- `tests/history_browser.rs` 五项公开接口测试：已知上传/下载/总量的跨年范围与日/月/周/季/年/日历一致；空日、闰日和无效日期范围；总量排序；用户设置往返；通过真实临时 `HistoryRecorder` 导入旧总量样本后的跨年一致性。
- `tests/history_window.rs`：关闭/重开继续记录且不重复累计；范围错误保持；导入样本上传未知、合计 3072 B；月历合计 3222 B；跨年空月；原生通知排序；最小窗口布局；设置持久化；设置写失败保留 Windows 错误码。
- 同一原生测试注入 100,000 个日记录，`refresh` 在一秒内返回，等待查询期间录入新的有效采样仍使原记录由 150 B 增至 250 B；列表只呈现 366 项/页。查询第 2/274 页后更新所有快照记录，结果保持第 2 页且数值正确变化。该完整原生测试最终运行约 0.77 秒。
- 合入 `f4d69d4` 后 `cargo test --all-targets`：82 项通过，1 项既有 probe ignored，0 失败；日志 `31-merged-tests.log`。
- 同版本 `cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`git diff --check` 全部通过。

本票原生交互验证为 private desktop 的真实控件消息与尺寸验证；未将其写成用户输入桌面的人工作用体验或 7 天试用。独立合并审查由集成流程完成。

## 独立审查与最终集成验收

2026-10-15，固定审查候选 `4b3e3a5eb59d8adc178af3d79a397049b19fa403`，与 `f4d69d4` 的差异分别完成 Standards / Spec 审查，两轴均为 0 项实质发现。复核覆盖日期首尾、跨年及闰日、分组和排序、未知方向传播、保存失败保留原文件，以及查询代号、后台线程与窗口释放顺序。

候选通过无冲突合并进入根目录集成分支；合并前为 `f21b5ca9bfd477de44a0b72fc32413970339a1f5`，已含 08 服务面板 Refresh 修复及 03 退出修复，合并提交为 `8bfcdbc5d58aaacc5332dcf1548fffddd2138739`。保留全部既有模块，`tests/desktop_exit.rs` 直接编译桌面实现的测试也通过，不需要增加重复模块声明。

在该代码集成提交上，使用命令局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` 完成：

- `cargo fmt --all -- --check`、`git diff --check` 通过。
- `cargo check --all-targets` 通过；日志 `E:/RIIR/TrafficMonitor-rs-notes/31-integration-check.log`。
- `cargo test --all-targets`：86 项通过、1 项既有 `crash_probe` ignored、0 失败；日志 `E:/RIIR/TrafficMonitor-rs-notes/31-integration-tests.log`。其中 5 项历史浏览接口测试和历史窗口 private desktop 测试全部通过，后者约 0.77 秒并包含 100,000 日分页、新采样及保存失败验证。
- `cargo clippy --all-targets -- -D warnings` 通过；日志 `E:/RIIR/TrafficMonitor-rs-notes/31-integration-clippy.log`。

此轮验收只执行自动测试及其隔离 fixture；没有启动实际用户桌面程序、安装服务、发起 UAC、重启 Explorer、改变 DPI 或请求外网。真实桌面交互与 7 天试用的边界保持原记录，不以此次测试替代。任务 31 置为 `resolved`；按照用户要求，本轮完成后暂停，不认领新任务。
