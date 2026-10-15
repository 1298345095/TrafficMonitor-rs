# 02：StartAllBack 任务栏嵌入验证

2026-10-15。任务 02 在独立工作树和 `codex/ticket-02-taskbar` 实现；没有修改 `E:/RIIR/TrafficMonitor-rs` 的工作区、原版文件或 StartAllBack 配置。原版由用户手动退出，用户已明确说明“我退出的原版”；本代理没有向原版发送退出指令，也没有重启 Explorer。

## 交付行为

`TaskbarDisplay::attach/update/status/detach` 封装经典任务栏发现、子窗口、DPI、文本绘制及一次占用。桌面提供同一次真实内存采样，任务栏不重复采集。实际 `WS_CHILD` 的父窗口为 `ReBarWindow32`，只缩减 `MSTaskSwWClass` 的右侧宽度；不对子窗口或 Explorer 注入、subclass 或更改配置。存在其他可见直接子窗口时明确拒绝占用，避免与另一份监控器反复缩减任务栏。

右键事件进入桌面程序现有原生菜单；双击进入已有桌面界面；退出命令销毁子窗口并释放字体。恢复任务按钮区域前核对宿主 PID、父子关系、宿主矩形及本程序上次占用的矩形，已被其他布局修改时不写回旧矩形。附着、失败和清理结果写入任务 06 的运行日志。

## 实机结果

- 环境：Windows 11 build **26200.9457**，x64；当前 Explorer 实际加载的 **StartAllBackX64.dll 3.9.27**；DPI **144 / 150%**。精确 PID、HWND、构建哈希及时间由 [JSON](02-live-taskbar.json) 保存。
- 进程令牌 `TokenIsElevated = 0`；无服务依赖、无 UAC 操作。
- 实际任务栏矩形为 `(0,1540)-(2560,1600)`；ReBar 为 `(72,1540)-(2193,1600)`。Rust 子窗口为 `(2069,1540)-(2193,1600)`，实际宽 **124 px**，完全位于 ReBar 内。任务按钮右边界从 **2193** 缩到 **2069**，与子窗口左边界精确相接。
- 连续读取桌面和任务栏的真实内存值，任务栏百分比与桌面同次值一致。桌面 MiB 数值在采样间变化；此前一次实机观察同时看到任务栏百分比 **36% → 37%**。没有静态占位数据。
- 隐藏桌面后向 Rust 子窗口发送原生双击消息，桌面恢复；向该子窗口发送右键上下文消息，实际原生菜单 `#32768` 出现；正常 Exit 命令结束进程，退出码 **0**。
- 退出后子窗口不存在；任务按钮区域恢复到完整的 `(74,1540)-(2193,1600)`；日志包含 `attach result=ok`、`detach ... Restored` 及同一运行的 `normal_exit`。
- [截图](02-live-taskbar.png) 直接截取实际任务栏，确认可读黑色内存文字。脚本也检查子窗口图像内存在足量深色字形像素，避免“有窗口但文字不可见”的误判。
- [第二实例记录](02-live-taskbar.occupied.json)：第一实例占用期间，第二实例没有创建任务栏子窗口，没有再次缩减宽度；界面和 ERROR 事件明确记录 `taskbar occupied by another visible child`；第二实例仍可正常退出。

本次 UI 自动化发送的是目标 PID 的真实 Win32 消息，并观察实际窗口；没有声称执行过物理鼠标点击。连续显示、任务按钮/托盘占用变化、DPI 变化和 Explorer 重建恢复由任务 **03** 验证，本记录不代替这些验收。

## Red → green 与验证方法

已确认测试边界为任务栏显示模块的公开接口和任务验收。`tests/taskbar_display.rs` 在独立、不可见 Win32 desktop 中创建真实 native fixture，逐项验证附着、更新/不可用、鼠标事件路由、占用冲突和正常清理。测试不修改用户输入桌面，也不 mock 自己的模块。每项初始失败和通过记录见 `02-red-*.log` / `02-green-*.log`。

最初实机截图暴露 composited taskbar 下 GDI 文本近乎透明：[失败截图](02-red-contrast.png)。显式设置文字颜色仍不足以修复；给子窗口添加 `WS_EX_LAYERED` 并用 `SetLayeredWindowAttributes(..., 255, LWA_ALPHA)` 建立自己的不透明绘图表面后，实机截图可读。测试可执行文件同时嵌入应用现有 Windows 10 compatibility manifest，使其能够测试 Windows 8+ 的 layered child 行为。

验证命令：

```text
cargo fmt --all -- --check
cargo check --all-targets
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build
pwsh -NoProfile -File scripts/smoke-taskbar.ps1 -Report .scratch/rust-rewrite/evidence/02-live-taskbar.json
```

最终自动检查输出为 `02-check.log`、`02-all-tests.log`、`02-clippy.log`、`02-build.log`。烟测保存本次运行日志内容，避免依赖之后可能被正常轮转删除的 AppData 日志。

交付前已合并最新集成提交 `ce4cc57`（包含任务 47 的代理排除修复）；上述格式、检查、**22 个测试**、Clippy 零警告及构建全部通过。任务 02 的 5 个 native 行为测试包含在其中。实机 JSON 对应的二进制 SHA-256 单独保留，不用之后仅更新依赖或验证记录的构建冒充那次实际运行。

## 合并后独立验证

Merger 审阅任务 02 的原生资源、回调及空间恢复实现后，将最终工作提交 `5849e804` 以 `--no-ff` 合并为 `4f765bf9e5ca`。在集成目录重新执行格式、全目标 check、**22 个测试**、Clippy 零警告及构建，全部通过；命令输出保存在 `02-integrated-*.log`。

随后运行集成目录构建产物的同一烟测：[实机 JSON](02-integrated-taskbar.json)、[截图](02-integrated-taskbar.png)、[第二实例拒绝占用](02-integrated-taskbar.occupied.json)。普通权限、Windows `26200.9457`、StartAllBack `3.9.27`、150% 缩放均再次核实；124 px 子窗口内存显示与桌面同步变化 **48% → 47% → 45%**。原生菜单出现、双击消息打开桌面、退出码 0、子窗口销毁及按钮右边界 **2193 → 2069 → 2193** 全部通过。截图中的文字清晰可读。仅对这次创建的两个 Rust PID 发送消息，两个进程均正常退出；没有操作原版或重启 Explorer。任务 03 的持续布局及重建恢复仍未验收。

## API 依据

先查询 Context7 的 Windows Rust 文档，再核对本机 pinned `windows = 0.62.2` 的实际绑定。Layered child 查询无匹配时读取 Microsoft 原始文档：[Window Features / Layered Windows](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)、[SetLayeredWindowAttributes](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setlayeredwindowattributes)。测试 manifest 的 linker 配置依据 Context7 返回的 [Cargo build-script outputs](https://doc.rust-lang.org/cargo/reference/build-scripts.html)。

当前使用可读的不透明白底黑字。更多任务栏外观选项属于任务 32；没有把这次单一版本/布局验证扩大为其他 Windows、StartAllBack 版本或多显示器支持声明。
