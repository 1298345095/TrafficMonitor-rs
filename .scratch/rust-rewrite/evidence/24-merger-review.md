# 24 独立增量复核与集成

2026-10-17，复核固定导入增量 `6fb574c..5dd099ca0ec3135fcdebf5b0370ce2e11b340485`，以及重试修复 `322fc61..53cae724a9bbbe34736bc213b8ce1d765d87b41e`。核心此前已有独立 Standards / Spec 审查且无剩余问题；本次没有重复硬件探针。最终冻结候选为 `292188ecc17c59fd5f565a5917b44b8dbd2db3b8`，包含当前 GPU/导入整合和 history fixture 修正。

## Standards

无剩余实质发现。实现遵循独立用户数据、原生 Win32 和全部 Rust 的 ADR；原始配置仅作为已授权快照保留，不重新打开源文件。新增窗口设置应用仍在所属 UI 线程同步执行，稳定状态及 HWND 生命周期沿用既有 owner；用户拖动消息只传递值，不传递借用指针。按相同设置组保护再次导入，与已有导入策略一致。

## Spec

初审 1 个 P2：`promote_retained_floating` 失败并撤回新文件后，桌面仍显示默认窗口，DPI 和正常退出会保存默认 native 文件，阻止下一次启动重试。`53cae724` 以待激活状态阻止自动保存，并只允许成功显式设置/导入或用户拖动确立新版选择。四个真实私有控制器进程验证失败退出后重试、用户选择后保护两条路径；原始 red 日志为 `E:/RIIR/TrafficMonitor-rs-notes/24-review-red-restart.log`，最终 36 个针对性测试和 strict Clippy 通过。复核修正后无剩余 Spec 发现。

映射检查覆盖隐藏反转、置顶、锁定、穿透、全屏隐藏、任务栏显示及完整坐标对；旧 receipt 和来源文件已消失仍可激活，已有 native 选择默认保护，明确覆盖只改映射字段，失败值/保存失败有独立结果及 Windows 原因。当前窗口即时样式/可见性和任务栏 detach 有真实私有窗口断言。

## 集成验证

- `b03963a8cfa78ce182541c44f3bd508f88a423c1` 以 `--no-ff` 合入冻结候选，随后 `593b215442f114cb48f9c9d39021be5276b61aa0` 合入仅 smoke 脚本/证据的 03 候选；两次均无冲突。
- 在该 clean integration 上运行 `cargo fmt --all --check`、`cargo test --all-targets` 与 `cargo clippy --all-targets -- -D warnings`：**132 passed / 0 failed / 2 ignored**，格式及 Clippy 通过。两个 ignored 为既有专用崩溃探针和人工 CPU 负载观察；不是本次回归失败。
- 原始记录：[fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/24-merger-fmt.log)、[全目标测试](24-merger-all-tests.log)、[strict Clippy](24-merger-clippy.log)。目标目录 `E:/RIIR/TrafficMonitor-rs-notes/build-integration`，jobs 2 和 SDK RC PATH 均仅在命令进程中设置。
- 24 的旧 combined 失败保留在 `E:/RIIR/TrafficMonitor-rs-notes/24-final-combined-tests.log`；同一固定 2300 ms 的 history fixture 也在其他并行分支出现超时。`e7641b567c434d702628b011f432a7617e24c749` 仅把该测试改为最多 8 秒、每 25 ms 观察独立磁盘历史记录的单调期限等待，worker 不被任何 UI/snapshot 读取，仍在 Drop 后重开并断言。生产历史采集代码未变。[单项检查](history-autonomous-persistence-focused.log) 1/1 通过，最终完整检查中 host_history 8/8 通过。

Standards：0 个剩余发现。Spec：初审 1 个，修正后 0 个。24 验收完成；实际硬件仍只覆盖已有单显示器 150% 记录，其他 DPI/工作区/全屏变化由私有原生 fixture 覆盖。此次 merger 没有启动可见探针、修改实际用户数据、系统 DPI、Explorer 或 SCM。
