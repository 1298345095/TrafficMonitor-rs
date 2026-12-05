# 03：任务栏持续显示与恢复验证

2026-10-15。独立工作树 `ticket-03-recovery/TrafficMonitor-rs`，分支 `codex/ticket-03-recovery`；起点已核对为集成提交 `a8f90ba39be6320155406b4dedd00bfc5b26034f`。使用 implement-spec / TDD；测试边界沿用用户已批准的任务栏公开接口与验收条件。

## 已实现

`TaskbarDisplay::reconcile` 在原有 attach/update/status/detach 边界上接收环境变化。桌面拥有独立 250 ms UI timer，并在 TaskbarCreated、显示/DPI/设置通知后立即检查。根据当前 ReBar 边界、按钮区域与 DPI 重新测量、更新字体及一次占用；重复检查不继续扣减宽度。宿主消失时保留最新监控快照与控制器入口，层次重新可用时重建唯一子窗口。托盘注册失败在 shell 恢复期间异步重试。

清理写回前同时验证仍携带本实例唯一状态指针的活子窗口、父子关系、宿主 PID、父窗口和按钮矩形；被销毁的子窗口不能为重建后或复用的 HWND 提供所有权证据。恢复空间时仍保持该活子窗口作为 generation witness，随后销毁自己拥有的窗口。窗口被外部 reparent 时仍销毁自己的窗口，但不写回旧宿主空间。

默认日志记录环境消息、布局变化、恢复 pending 原因及恢复成功；状态包括 root/PID/parent/view/DPI/可见性。`since_unavailable_ms` 是从检测到不可用起计的时长，包含任务栏完全消失时间，不能冒充从新 root 创建起算的恢复时长。

## 自动/native fixture 证据

原有 `tests/taskbar_display.rs` 的 native fixture 在独立、不可见 Win32 desktop 中运行，未调用 SwitchDesktop，也不访问用户任务栏。新增公开接口检查包括：

- 缩小、扩大、移动宿主后内容仍与按钮区域相接，多次 reconcile 不重复扣宽；正常退出恢复当前布局。
- 连续三次真实 fixture 窗口层次销毁/重建后保留最新快照、原控制器菜单路由，每次都只有一个子窗口。
- 只销毁本程序 child、保留既有 shell 与占用时，恢复最新快照并复用原保留条带，不进行第二次缩宽；正常退出仍精确恢复原按钮区域。该场景经 `03-red-child-recovery.log` → `03-green-child-recovery.log` 验证。
- 子窗口已消失、宿主已重建或自身窗口被 reparent 后的清理，不把旧空间写回无关宿主。

`03-red-layout.log` 保留首次公开 reconcile tracer 的编译失败，`03-green-layout.log` 保留通过记录。其余 fixture 和全目标测试结果见 `03-tests.log`；strict Clippy 见 `03-clippy.log`。这些是原生窗口 fixture 行为证据，不是实际 Explorer 重启或用户显示缩放变更的证据。

已合并集成 tip `ee4663b`（含任务 04 网速/CPU/连接选择、电源恢复、受控 LAN 验证与后续证据）。最终 child-only 修复后 fmt、all-target check、**33 个测试（含 11 个 taskbar native fixture）**、strict Clippy 和构建通过，输出见 `03-fmt.log` / `03-check.log` / `03-tests.log` / `03-clippy.log` / `03-build.log`。fixture 每个行为已在一次性独立子进程中执行；控件可能保留 native helper window，测试不再在进程退出前强制把该线程切回原 desktop，避免无意义的 ERROR_BUSY teardown 失败。未切换用户输入 desktop。

API 查询先通过 Context7 的官方 Win32 文档库，查询 TaskbarCreated、child destruction 和 DPI 消息；具体 Rust 调用由 pinned `windows = 0.62.2` 绑定及实际编译校验。Context7 返回的 DestroyWindow 文档明确父窗口销毁会销毁 child；DPI 文档区分 top-level 与 child 通知。

## 实机验收准备与未完成项

`scripts/smoke-taskbar.ps1 -RecoveryWatchSeconds <秒>` 新增观察阶段。脚本仅启动/正常退出它自己创建的 Rust PID；观察 root HWND/PID 的变化、以 nominal 25 ms 周期发现新 root、确认唯一可见且未裁切/重叠的子窗口、记录恢复毫秒数与每次布局/DPI/文字，最后测试实际 native 菜单、打开主界面及正常退出。脚本不重启 Explorer、不改变显示设置、不发送 synthetic TaskbarCreated；实际 shell/设置操作必须另行协调。轮询记录是 first-observed root 的时间，不冒充精确的系统创建时刻，25 ms 是请求的轮询间隔而非操作系统调度上限。

## 已完成的非破坏实机检查

[基线 JSON](03-live-baseline.json) / [截图](03-live-baseline.png)：Windows **26200.9457**、Explorer 已加载 **StartAllBack 3.9.27**、x64、DPI **144 / 150%**，Rust 普通权限。5 秒观察期间只有一个可读的 **124 px** 子窗口，桌面与任务栏同次真实内存值一致。实际 native 菜单、双击消息打开主界面、退出码 0、子窗口移除和按钮边界 **2193 → 2069 → 2193** 通过。没有声称物理鼠标点击。

child-only 修复及最新集成后的 [最终基线 JSON](03-final-baseline.json) / [截图](03-final-baseline.png) 再次通过同一观察、菜单和清理检查，PID **11612** 正常退出，实际二进制 SHA256 **62498B2053429EBC947066C949B422B7C506D24098B5EC42A8C992E7433CA9F9**。该二进制是在提交 child-only 修改前从相同源文件构建，旧 build-script 仍在构建 ID 中记录当时 HEAD `4b38e2b`；不把这个旧 revision 字符串冒充最终提交，实际证据以二进制 hash、构建时间和保存的原始运行日志为准。任务 07 的构建身份修复尚未进入本分支。

[占用 JSON](03-live-occupancy.json) / [稳定占用截图](03-live-occupancy.occupants-steady.png)：在同一实际任务栏创建 12 个测试自己的最小化顶层窗口，各自设置独立 AppUserModelID，任务按钮区域被挤满并缩短现有按钮文字；监控仍位于右侧保留区域、可读、唯一、未裁切或重叠。测试创建 3 个自己的通知图标，随后只销毁自己的这些窗口/图标，不改 shell 的图标显示策略或 StartAllBack 配置。现有 overflow 策略把这些通知图标隐藏，ReBar 右边界仍为 2193，**本次不能作为通知区域实际宽度变化的证据**。最终 native 菜单/打开/退出与当前空间恢复通过。

占用 fixture 的首次 AppID 版本发现 WinForms `Application.ExitThread` 会先 dispose Form，再进入 finally；finally 读取已 disposed Handle 导致 helper PowerShell 异常。已把窗口属性清理移到 ExitThread 之前并跳过 disposed Handle；最后一次完整 12 秒占用检查通过。那次 helper 异常遗留的本次 Rust PID **46924** 仅通过其自有控制器正常 Exit；其运行日志确认 `detach Ok(Restored)` 和 `normal_exit`，没有终止其他进程。该错误发生于测试 helper，不冒充应用崩溃。

任务 03 保持 **in-progress**；尚未重启真实 Explorer、改变真实显示 DPI 或实际改变通知区域宽度。重复 Explorer 重建、从新 root 建立起 5 秒时限及 DPI/通知区域变化验收仍待协调后的记录，不能用 fixture 或 synthetic broadcast 替代。

## 与任务 07 集成后的检查

候选 `0cbf1de32e156b981a0f77fe97d0a85938446e7e` 已无冲突合入 `codex/rust-rewrite`，合并提交为 `5338444300b6d52cc112c5c8c3c86ca638ec3fe4`，第一父提交 `300318f3376ff1fbb944975dbbe4a5bd0a1294c6` 已包含任务 07 的最终检查及构建身份修复。核对自动合并后的 `src/desktop.rs` 同时保留 07 的崩溃处理安装/诊断入口和 03 的独立恢复 timer/reconcile。

在该干净合并提交上、使用 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` 依次通过 `cargo fmt --all -- --check`、`cargo check --all-targets`、`cargo test --all-targets`、`cargo clippy --all-targets -- -D warnings` 与 `cargo build`。测试共 **38 passed / 0 failed / 1 ignored**；ignored 为仅供一次性子进程启动的 `crash_probe`，对应崩溃行为由其余测试实际执行。11 个任务栏 native fixture 全部通过，均使用不可见独立 desktop。原始输出见 `03-integrated-{fmt,check,tests,clippy,build}.log`。

[集成构建记录](03-integration-build.json)保存源提交、实际 EXE SHA-256 和归档路径；嵌入构建 ID 为 **`0.1.0-5338444300b6-1792057849153`**，已从 EXE 检查其包含当前合并 revision。通过 `tools/archive-symbols.ps1 -Profile debug` 保存该次精确 EXE/PDB 并核对 CodeView/PDB GUID 与 age 相等，见[符号清单](03-integration-desktop-symbols.json)。归档位于 `E:/RIIR/TrafficMonitor-rs-notes/integration-03-symbols/0.1.0-5338444300b6-1792057849153/desktop/`，后续 target 重建不会覆盖该证据。

在任务 30 明确释放实机任务栏时段后，使用上述精确归档 EXE 执行 `scripts/smoke-taskbar.ps1 -RecoveryWatchSeconds 5`，不加 `-ExerciseOccupancy`。普通权限 PID **3460** 在同一 Windows **26200.9457** / StartAllBack **3.9.27** / **150%** 环境通过唯一 **124 px** child、同次内存读数、native 菜单、双击消息打开主窗口和正常退出检查；按钮区域 **2193 → 2069 → 2193** 精确恢复，日志记录 `detach Ok(Restored)` 和 `normal_exit`。见[基线 JSON](03-integration-baseline.json)、[截图](03-integration-baseline.png)和 `03-integration-baseline.log`。此时 07 崩溃处理安装亦为 `ok`。测试结束后已释放实机时段。

本次没有重启 Explorer、改变显示设置或运行网络测试；观察仅有 `visible_layout`，没有实际 root 重建事件，不计作恢复验收。真实恢复观察待协调后使用 `scripts/smoke-taskbar.ps1 -Executable <精确归档 EXE> -Report <独立 JSON 路径> -RecoveryWatchSeconds 180`，不加 `-ExerciseOccupancy`。等待 `RECOVERY_WATCH_READY` 后再协调人工/已授权系统操作；仅有 `result=passed` 不表示已验证 Explorer 恢复，还必须检查实际 `root_first_observed` → `visible_recovered` 事件及逐次恢复时长。计时仍是 first-observed root，不能改称精确创建时刻。任务 03 继续 **in-progress**。

## 首次真实 Explorer 恢复与退出回归修复

使用前述精确归档 EXE `0.1.0-5338444300b6-1792057849153`（SHA-256 `067CE59721A8DAFF02F90F8B9D39C089CBA8CC28B5C9014AFDA2FE9F7FE83157`），在用户授权的三次重启额度内实际只执行了第一次，Explorer PID **14144 → 29000**。见[系统操作记录](03-real-explorer-01-action.json)、[完整观察 JSON](03-real-explorer-01.json)、[实际日志](03-real-explorer-01-desktop.log)和[截图](03-real-explorer-01.png)。新 root 首次被观察到后 **311 ms** 恢复唯一可见 child（`child_count=1`），内容和菜单入口恢复；最后 Menu Exit 验证失败，因此这次整体结果为 failed。按失败停止约定，后两次未执行。

实际日志第 15–23 行记录 Explorer 消失期间的 `tray_tooltip` 更新失败，第 26 行托盘重新注册成功，第 29–30 行记录退出请求和 `detach Ok(Restored)`，第 31 行却将此前的 tooltip 错误作为最终 `run failed`。`scripts/smoke-taskbar.ps1` 的失败条件同时覆盖退出超时和非零退出码，仅凭该条消息不能推断进程挂死。根因是 tooltip 调用 `failure` 永久保存旧错误；即使 shell 已恢复，该错误仍使桌面 runner 返回 Err，并进入主入口的错误对话框/失败退出路径。未发现独立脚本错误，本次未修改 smoke 脚本。

协调线程后续查询未发现本次测试程序进程残留；用户是否曾手动关闭错误对话框未知，因此不声称实际进程挂死，也不把后续无残留解释为此次已自动返回退出码 0。

`tests/desktop_exit.rs` 沿公开 `desktop::run_with_data(&UserData)`、真实 Win32 消息和公开诊断日志验证：在一次性子进程的私有不可见 desktop 上运行真实窗口、计时器、`Shell_NotifyIconW` 与菜单 Exit。该 desktop 的 `Shell_TrayWnd` fixture 在系统边界短暂拒绝真实通知请求，再恢复接收，随后发送 shell 重建通知；未访问用户任务栏或切换输入 desktop。显式数据根入口仅把原 `run()` 的已知文件夹选择与 runner 分开，生产入口仍使用同一用户目录。

确定性反馈命令：`cargo test --test desktop_exit -- --nocapture`，target 位于 `E:/RIIR/TrafficMonitor-rs-notes/build-fix03`。修复前 [red](03-exit-red.log) 在约 0.58 秒重现 `Menu Exit after recovery returned Err("tray tooltip: Shell_NotifyIconW(NIM_MODIFY) returned false")`，同时保留 `tray_recovery ok` 与 `exit_requested ok`。修复只把 tooltip 更新失败写入 ERROR 事件，不再把可恢复的 shell 更新错误写入永久退出失败槽；其他失败路径未清除。修复后 [green](03-exit-green.log) 验证故障日志仍存在、托盘恢复后 Menu Exit 返回成功并写入正常退出标记；另一个反例把真实 `last-desktop-run` 文件替换成目录，确认退出持久化错误仍返回 `io::Error`。

候选已无冲突合入当前集成 `2ea202e`（含任务 45）。在该源状态上 `cargo fmt --check`、`cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（**63 passed / 0 failed / 1 ignored**）及 `cargo build` 全部通过，见 `03-exit-{fmt,check,clippy,tests,build}.log`。ignored 仍为仅供子进程运行的 crash probe。

本轮没有再次重启真实 Explorer。**03 仍为 in-progress**：修复后的真实重建后退出、重复恢复、DPI 和通知区宽度变化仍待后续授权时段验证；私有 desktop 测试不替代这些实机验收。按用户要求本轮收尾后暂停。

## 退出修复独立复核及集成

固定候选 `96b5de7fae628d52afe988ca751fa953d3e036e3` 相对 `2ea202e` 经 Standards / Spec 两轴独立只读复核，均为 0 项发现。主审核实修改只让 tooltip 更新失败保留 ERROR 事件而不占据永久退出失败槽；其他 `failure` 路径未清除，诊断写入与正常退出标记写入失败仍传播错误。私有 fixture 通过真实 `Shell_NotifyIconW` 的系统消息边界触发故障，沿生产 runner 的真实重建消息和菜单 Exit 路径完成回归。

已无冲突合入基线 `493220d336de4a8597c61cb6b2360296a6c80839`（含 05 / 08 / 18 / 30 / 45），合并提交 `7e7dc09d9644dcad131a32aca2d57757e52301f1`。直接编译 `desktop.rs` 的测试补齐 18 的 `history_import_window` 和 08 的 `service_panel` 模块声明，保留全部生产入口及接线。

使用局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`，集成 [格式](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/03-exit-merger-fmt.log)、[全部目标编译](03-exit-merger-check.log)、[全部目标测试](03-exit-merger-tests.log) 及 [严格 Clippy](03-exit-merger-clippy.log) 均通过：**81 passed / 0 failed / 1 ignored**，ignored 为既有 `crash_probe`，包含两个退出回归与 12 个任务栏 fixture。只执行自动化隔离测试，没有启动真实桌面程序、重启 Explorer 或发送真实用户通知。03 继续 **in-progress**，未把本次检查改称修复后的实机退出验收。
