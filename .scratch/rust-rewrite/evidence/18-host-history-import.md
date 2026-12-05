# 18 宿主历史流量导入验证（2026-10-15）

分支 `codex/ticket-18-history-import`，指定工作树 `C:/Users/ctrls/.codex/worktrees/ticket-18-history-import/TrafficMonitor-rs` 从集成 `07bb94b` 开始；实现候选 `f09086a`。交付前同步集成 `fc92b2b`（含 05 设置和 30 网络详情），冲突仅将桌面状态字段以及 worker 的导入/刷新间隔方法合并保留。

## 原版格式与规则

- 已只读核对原版仓库 HEAD 为固定提交 `930f17533d6098989ebad62f210aa97d75ef174b`。`TrafficMonitor/HistoryTrafficFile.cpp:28–41,53–77` 写 `lines: "N"` 和 `YYYY/MM/DD UP/DOWN` 或 `YYYY/MM/DD TOTAL`；`CommonData.h` 和该文件 428–429 行确认 KiB × 1024。旧 `TOTAL` 保留为 `unknown_direction_bytes`，上传/下载未凭空填充。
- 解析接受 LF/CRLF，严格校验头部数量、完整记录、无符号十进制、1900–3000 年内真实公历日期、单值转换和同日/合并总量溢出；失败包含来源路径和行号。重复日期按方向相加，零记录保留，未来日期在预览中明确提示并保留原日期。
- 一次性导入保留**一个原版快照贡献**。确认新快照会替换此前原版贡献，Rust 原生历史全部保留；同日的原生/原版贡献相加。相同日期和方向贡献在重复操作、复制路径、重启后均返回“已导入”，不再次增加。不同快照不猜测重叠数据来自不同流，因此采用明确展示的替换规则。
- `host-traffic.json` 延续版本 1、字节单位及 `native_days`，增加可选 `legacy_import`（格式标记、实际来源路径、原始记录数、导入 Unix 时间及分日期方向贡献）。旧无导入的版本 1 文件仍可读取。贡献与来源收据同一次同步临时文件后原子替换；保存失败还原先前导入和原生 dirty 状态。
- `DailyTraffic` 增加 `unknown_direction_bytes` 和 `directional_complete()`；`total_bytes()` 含未知方向。与任务 31、45 协调：浏览不得把未知显示为下载，提醒阈值使用包含未知方向的合计。`LocalDate::parse` 及年月日 getters 供 31 使用。

## 原生入口与并发归属

- 任务栏/托盘菜单 40700“导入原版历史流量…”打开 `TrafficMonitorRs.HistoryImport.v1`。控件 1800 为可编辑来源，Roaming 默认值只是候选；1801 展示预览/结果；40701 触发预览和明确的 Yes/No 确认。预览包括实际路径、日期范围、记录数、字节总量、未知方向、未来日期和替换规则。
- 确认后将已读取的来源快照发送给 `MonitorWorker`，UI 不等待提交。只有该 worker 的同一个 `HistoryRecorder` 处理 native 观察和导入，避免第二个文件写入者覆盖新采样。结果只在保存完成后报告成功；失败保留此前导入并显示原因。预览与提交失败均进入 `host_history` 日志，文件错误保留原始 OS 码。
- 原生历史 ListView 继续显示原日期和包含未知方向的合计；未知方向日期的上传/下载注明仅已知值，避免零值被误认为完整拆分。状态中可查看持久化来源与范围。31 将在同一语义上扩展完整浏览。

## 公开行为及真实原生验证

`tests/host_history_import.rs` 五项：

1. 独立固定样本：14 日 `1/2` → 上传 1024 / 下载 2048 B，13 日 `3` → 方向未知 3072 B，12 日 `0/4` → 下载 4096 B。重复、复制路径、重启均不重计，来源原字节保持一致。
2. 已有新版上传 7 / 下载 11 B，首次导入后合计 3090 B；用另一个包含同日重复记录的快照替换后为上传 2055 / 下载 3083 / 未知 1024 / 总计 6162 B。临时文件路径被真实目录占用时提交失败，历史文件与内存旧贡献不变；移除障碍重试成功。
3. 缺失文件、空文件、头部计数不符、非法公历日期、负数、KiB 转换溢出、缺失下载值、同日总量溢出均返回可定位错误，不创建完成记录，原字节不变。
4. 闰日、零值、重复日期与未来日期保持日期；未来日期明确提示。
5. 真实采样 worker 运行中导入，预置原生 18 B 与原版 5120 B 重叠日重启后精确为 5138 B，当前日采样同时保留；通过公开结果接口观察持久化成功。

`tests/history_import_window.rs` 在子进程创建私有不可见 desktop，不切换用户 input desktop：真实 Edit 填入不存在的来源，返回包含文件名和真实 Windows 码的错误且无保存；再填入样本并自动响应真实来源确认 MessageBox，worker 保存后读取真实结果 Edit 为“导入成功”和 6144 B，关闭重开后重启记录器仍有未知方向贡献，源文件字节不变。

`tests/history_window.rs` 延续任务 17 的关闭/重开验证，追加导入旧总量：实际 ListView 第二行下载列含“未知”提示，合计列为 3072 B，无重复行。

## 检查与边界

TDD 红灯 `18-red-import.log`、`18-red-worker.log` 分别确认缺少公开导入模型/事务和 worker 命令接口。对应绿灯及事务、原生窗口日志见 `18-green-*.log`、`18-native-window.log`、`18-history-unknown-view.log`。完整基线候选 `cargo test --all-targets` 通过，另有原有手动崩溃探针 ignored。

同步 `fc92b2b` 后的交付检查全部通过，分别记录在 `18-integration-{fmt,check,tests,clippy}.log`：`cargo fmt --check`、`cargo check --all-targets`、`cargo test --all-targets`（62 通过、1 个原有手动崩溃探针 ignored）、`cargo clippy --all-targets -- -D warnings`。

所有 cargo 命令局部指定 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-18`，没有修改全局环境配置。用户当前原版数据仅只读查看首尾格式；没有将其导入真实新版目录。所有测试使用自建样本与独立临时目录。本票没有启动真实任务栏界面、重启 Explorer、修改 DPI/系统网络、额外外网下载或安装服务。插件历史和配置导入仍属任务 20/16。

## 独立审查及合并验证

2026-10-15，固定候选 `6c66c857d9c1b134736a4781dacdf655f1f58fa5` 相对 `fc92b2b` 经 Standards / Spec 两轴独立只读审查，两轴均为 0 项发现。主审另核实本机原版仓库 HEAD 为 `930f17533d6098989ebad62f210aa97d75ef174b`，逐项对照其 writer 和 `E:/RIIR/TrafficMonitor-rs-notes/migration-research.md`，核对未知方向、日期/总量溢出、语义去重、单快照替换、原生增量保留、worker 单写入及收据与数据一同提交，未发现阻断项。

合并基线为已含 45 提醒的 `2ea202e650eb02b7cfd27735f93f96a6a3e1f69c`。`desktop.rs` 的并列状态字段、菜单、初始化、窗口创建及命令冲突均保留两边意图：45 提醒与 18 导入分别具有独立入口、窗口和命令处理；提醒仍读取包含未知方向贡献的 `total_bytes()`。未更改导入规则或提醒策略。

合并后 [格式](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/18-merger-fmt.log)、[全部目标编译](18-merger-check.log)、[全部目标测试](18-merger-tests.log) 与 [严格 Clippy](18-merger-clippy.log) 全部通过：67 passed，1 ignored（既有 `crash_probe`），包括 12 个隔离任务栏 fixture，以及导入确认和历史窗口的私有 desktop 测试。命令局部指定 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`。本次合并没有运行真实桌面、任务栏、通知、外网或服务操作，没有导入真实原版数据。
