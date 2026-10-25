# 50：根门禁失败诊断补充

2026-10-24。原候选 `0b6a68a5f599ffd5e231af39a667ab2c99e587dc` 的根全目标门禁失败，未合入 canonical。本补充记录实际诊断和最窄 fixture 修正；不替换原始候选、原 manifest、原 RED/GREEN 或独立审查记录。新修正的独立窄 closure 和重新集成门禁由根负责。

## 反馈入口和实际失败

原 [根完整日志](E:/RIIR/TrafficMonitor-rs-notes/ticket50-root-0b6a68a-tests.log) 的 `desktop_exit` 为8 passed / 1 failed；父进程仅看到 hidden child exit101，真正子断言因 `CREATE_NO_WINDOW` 且没有 stdio 捕获而丢失。该次自有 fixture `tm-desktop-exit-22620-1792874500118241000` 的日志和保存状态已复制到下述新证据目录；它确实到达 intentional 保存失败80，但未删写入 blocker 就退出。

依 diagnosing-bugs 先建立可见反馈：`f66895557ab2e12a41ed2bed6557b1183999fa47` 仅增加 hidden child 的 stdout/stderr 文件捕获，保留原 `CREATE_NO_WINDOW`、`SW_HIDE`、用例和所有语义断言。首次单例通过不能证明修复；随后对同一 exe 精确用例最多20次、首次红即停，第3次失败，耗时约0.72秒。

可由代理独立执行的 tight loop 为同一测试 exe 的：

```text
desktop_exit-9f203d1cd12d2464.exe --exact floating_and_taskbar_commands_preserve_collection_and_tray_recovery --test-threads=1 --nocapture
```

设置测试专用 `TM_HIDDEN_FIXTURE_LOG_DIR` 到外部诊断目录可保留失败子输出。`repro-3.log` 显示真正子断言为读取错误框后 `message.contains("当前悬浮窗已生效，但未能保存到")` 失败，`message` 为空。不是 alpha、持久化值或恢复行为的断言失败。

## 假设及单变量观测

在根向用户说明后才验证以下按序假设：H1 对话框 HWND 出现早于 Static 子控件/正文初始化；H2 取到另一个对话框；H3 实际文字或语言错误；H4 读取前对话框已销毁。各自的区分信号为同一 HWND/PID、Static 数量、非空文字及存活状态。

`873bd92345105586793bd42e31dd38ea703de37a` 加入唯一 `[DEBUG50-dialog]` 观测，**仍保留原空字符串断言，未把稍后读到的文字交给断言**。同一用例第5次 RED，`h1-probe-5.log` 记录：

- initial：HWND `0xd6102c`，预期与实际 PID均29680，thread23680，live=true，Static数0，正文空。
- 5毫秒后的step1：相同 HWND/PID/thread，live=true，Static数2；正文精确包含当前已生效但未保存、该自有 `floating-settings.json` 路径及 os error80。

这次观测确认 H1，并排除本次 H2/H3/H4。`FindWindow` 能找到窗口不代表 MessageBox 的子控件已初始化；原 fixture 读取时机错误。未发现需要改动产品保存逻辑的依据。

## 修正和验证

`780d50ec11d673adacd167fbd444768942d87be1` 仅把现有正文读取放入已有有界 `wait_until`，就绪条件是**任意非空正文**，随后仍立即执行原精确内容/路径断言。稳定但错误的非空文字不会被循环跳过。实际 blocker、40%旧 durable 值、关闭错误框、移除 blocker 后明确选择80%保存、穿透/隐藏/恢复、任务栏切换、退出与诊断断言全部保留；没有改产品源码。

780d源码同一精确用例20/20通过，`green-repeat-summary.json` 和20个原始日志均保留；随后 `desktop_exit` 9/0通过。定向严格 Clippy 发现 helper 行数与显式默认类型写法，最终 `b48e8bbeaaeeb876c23907780524856318f441d5` 仅补充同一资源作用域的 lint 理由和 `HANDLE_FLAGS::default()` 显式类型，未改变运行语义。b48的最终 `desktop_exit` 9/0、`cargo clippy --test desktop_exit -- -D warnings` 与 fmt通过。没有由实施者重跑完整门禁或旧矩阵。

诊断用 `[DEBUG50-dialog]` 已从最终测试源码移除，原观测输出保留为外部 debug artifact。合理的失败捕获继续保留：标准输出文件及 NUL输入由 Rust `File` RAII 持有；STARTUPINFO借用存活句柄，子进程创建后父句柄继承标志清回；原等待、进程句柄关闭和隐藏启动语义保持。child退出后关闭父输出文件再读取，失败断言含输出路径和真实正文，成功删除该临时捕获文件。

相对0b，最终唯一非MD改动为 `tests/desktop_exit.rs`；`src/` diff为空。原浮窗产品代码、PNG/BMP含义、导入与保存契约均保持。此前 fullscreen-hidden→recover→visible 的新增回归直接调用 `FloatingWindow::observe_fullscreen/recover`；controller证据为既有命令集成和调用 `view.recover()` 的固定源码追踪，未宣称新增 controller fullscreen 专项实机回归。

## 冻结和交接

- 外部目录：[root-gate-diagnosis](E:/RIIR/TrafficMonitor-rs-notes/ticket50-floating-preferences/root-gate-diagnosis)。原 gate、自有 fixture 副本、capture-only RED、H1 probe RED、全部有界 GREEN 和中间 lint失败均保留，不覆盖旧材料。
- 最终非MD源码：`b48e8bbeaaeeb876c23907780524856318f441d5`。
- [新 manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket50-floating-preferences/root-gate-diagnosis/manifest-b48e8bb.json)，SHA256 `A29703339080B363055E6B771F89AAB7703C7F1DC2BDCD43C94CFD3AE6861DB5`；包含原 root gate/原 manifest hash、源码、实际执行的 desktop_exit EXE/PDB及所有新原始证据 hash。冻结副本为同目录 `frozen-b48e8bb/`，不是可变 target49。
- 本文后的提交仅MD，交接时校验与b48非MD等价。根完成原两轴窄closure和必要唯一集成门禁后裁定六AC；本实施者不据20次GREEN自称全目标门禁通过，也不提前闭票。

全部 native 操作继续限于自有、非输入私有 desktop 的 fixture；没有操作当前输入桌面、鼠标/键盘、DPI设置或 Explorer，没有新增服务/网络实际试验，没有读取无关用户临时数据。诊断及本轮50/43/55收尾完成后按用户要求暂停。
