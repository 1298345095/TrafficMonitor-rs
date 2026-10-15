# 04 集成验证

2026-10-15，合并实现分支最终提交 `8283d1c76c6f6d93fba7c9c66ec7c3aeec6b2be6` 到 `codex/rust-rewrite`，使用 `--no-ff` 生成集成提交 `a04a2c23a4389191df94b0babf6f189265b2f350`。已复核其包含任务 02 的 `a8f90ba`，共享桌面控件、任务栏更新、窗口与采样线程生命周期、计数器重建基线和结构化状态转换日志没有发现合并阻塞问题。

集成分支上 `cargo fmt --check`、`cargo check --locked`、`cargo test --locked --test update_proxy`（3 项）、`cargo test --locked`（27 项）、`cargo clippy --locked --all-targets -- -D warnings`、`cargo build --locked` 全部通过。[全部测试](04-integrated-tests.log)、[代理夹具针对性测试](04-integrated-proxy-tests.log) 及同前缀的 fmt/check/clippy/build 日志保留了输出。继承的 Windows nonblocking 测试 socket 问题只通过 accept 后显式恢复 blocking 修复，没有改变生产代理策略。

随后对同一集成二进制顺序运行 metrics、taskbar、desktop 和 updates 原生 smoke，全部通过。二进制 SHA-256 为 `A4993CF9F5696F14BCA70E28458B691D6D1EAAD6323D6DECD11273CFE2E928BB`；本次嵌入构建标识包含 `a04a2c23a438`。证据见 [指标与恢复通知](04-integrated-metrics.json)、[任务栏及精确空间恢复](04-integrated-taskbar.json)、[第二实例拒绝重复占用](04-integrated-taskbar.occupied.json)、[桌面与托盘](04-integrated-desktop.json) 和 [帮助与更新](04-integrated-updates.json)。已查看[桌面截图](04-integrated-desktop.png)，指标、连接入口、诊断设置和构建信息没有重叠。

各脚本仅操作自己启动的进程和窗口；全部完成后没有遗留 `TrafficMonitor-rs` 进程。任务栏截图与报告保留本次实际环境下的嵌入、退出和还原证据。没有重启 Explorer、修改网络、安装服务或修改原版程序。

任务 04 仍为 **in-progress**，最后一项受控真实网卡传输验收保持未勾选，依赖任务不解除阻塞。此次没有重试被自动审批拒绝的外网下载。公开计数器测试与自有窗口 resume 通知只证明已实现的恢复逻辑，实际休眠和物理网络切换仍属于任务 22 的验证范围。

后续追加：限定四包的 LAN 验证已经单独授权并完成，提交 `84fa67e` 合并为 `923f8d2`。独立复核联合受控 LAN 传输、此前空闲零值与恢复证据接受最后一项验收，任务 04 的 Progress 现为 resolved。背景流量不能与四包贡献分离，外部下载没有执行，详情见 [最终验收复核](04-metrics.md#最终验收复核)。追加示例只做编译、格式、严格 lint 与 5 项现有基础监控测试，没有再次运行发包示例。
