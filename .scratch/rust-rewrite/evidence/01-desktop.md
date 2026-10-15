# 01：普通权限桌面程序验证记录

2026-10-15 在票 01 独立工作树实施。起点为集成分支 `d7ee3cc`，交付前已合入集成分支 `c252d81`。本票只覆盖桌面起点；任务栏嵌入、采集服务及完整诊断扩展分别由后续任务负责。

## 交付行为

- `cargo run` 或运行 `target/debug/TrafficMonitor-rs.exe` 打开原生 Win32 窗口。每秒读取真实物理内存，显示 MiB 和百分比；同一读数用于托盘提示。采样失败产生明确的不可用读数，不用零替代。
- 关闭窗口隐藏至托盘；激活托盘图标恢复窗口，右键原生菜单提供“打开主界面”和“退出”。退出销毁窗口、计时器和通知图标，随后退出进程。
- 清单为 `asInvoker`，无旧插件加载和服务依赖。采用微软 `windows = 0.62.2` 的发布绑定，edition 2024；实际工具链 `rustc 1.98.1`，host `x86_64-pc-windows-msvc`。
- 使用 shell 的当前用户 LocalAppData 已知文件夹，追加 `TrafficMonitor-rs`。本次运行的日志位置直接显示在主窗口；`logs/desktop-<run_id>.log` 保存开始与正常退出，包含时间、版本、PID 和运行标识。尚不实现票 06 的轮转及详细调试入口。

## Red → green

沿已认可的基础监控、用户数据和桌面界面边界逐个推进，没有内部协作者 mock。

1. `ordinary_user_can_read_real_physical_memory` 最初因没有库与公开采样接口而编译失败；接入 `GlobalMemoryStatusEx` 后通过，读取正的物理总量且使用量不超出总量。
2. 显示与失败状态测试最初因没有 `display_text` 而出现 E0599；实现后，已知 4 GiB / 16 GiB 样例显示 `4096 MiB / 16384 MiB (25%)`，访问拒绝状态显示 `不可用（错误 0x80070005）`。
3. 当前用户数据与运行记录测试最初因缺少 `user_data` 接口而编译失败；实现后验证目录独立、一次运行的开始/退出均能从公开日志材料读取且运行标识一致。测试只删除自己创建的日志。
4. 原生进程 smoke 在初始 Hello World 程序上失败：`Rust desktop window did not appear`。实现原生窗口和托盘后，真实窗口、实时采样与生命周期检查通过。扩展日志位置检查曾在缺少对应控件 ID 时失败，补齐原生控件后通过。

## 最终自动与实机检查

- `cargo fmt --all --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`：3 个行为测试通过。
- `cargo build`：Windows x64 Debug 构建通过。
- `pwsh -NoProfile -File scripts/smoke-desktop.ps1`：真实普通权限进程的外部验证通过，详细值见 [保存的 JSON 记录](01-desktop-smoke.json)。脚本只对自己启动的 PID 所属窗口发消息，不重启 Explorer、不操作原版实例；在完成或失败时清理自己的进程。

外部验证读取目标进程的 TokenElevation，确认未提权；读取真实 STATIC 文本，在测试脚本触碰 512 MiB 物理页后再次读取，确认数据随采样变化。`Shell_NotifyIconGetRect` 证实通知图标已登记，关闭窗口后进程仍存活且窗口隐藏；正确打包的 v4 通知回调恢复窗口；上下文回调产生本进程的真实原生弹出菜单，分派其正常 `WM_COMMAND` 退出命令后进程以 0 退出，Shell 图标已移除。本次开始与正常退出记录的运行标识相同，材料保存在独立 LocalAppData 目录。

托盘操作采用外部 Win32 消息验证，**未声称物理鼠标点击或物理菜单选择已测试**。本环境没有可用的原生 CUA；尝试的键盘菜单输入未取得可靠前台条件，因此最终脚本不用全局输入，明确验证真实菜单及它的命令处理。采样失败状态通过公开显示模型测试和 UI 分支核对，没有向操作系统内存 API 注入故障。Windows 10、任务栏嵌入和七天稳定性不属于本票的已验证结果。
