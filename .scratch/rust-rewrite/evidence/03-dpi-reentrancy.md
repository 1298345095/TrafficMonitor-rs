# 03/11 — 同步任务栏回调重入修复

用户日期 2026-10-23（America/Los_Angeles）；原始记录保留其 UTC，不改写时区。实际系统缩放失败及清理见 [d066 失败记录](03-11-dpi-d066c5e5-failure.md)。本记录只确认代码修复和私有桌面回归，不宣称新的真实 125% → 150% 验收。

## 精确修复

- 基线 `1c3938bf2a6a4c3cbcdd54fca5806fc4de8ff9b9`；审查候选 `1216818cd928c51ff3401504d3e48cd8005a7cad`。
- 实际保存的调用链为 `WM_TIMER → reconcile → SetWindowPos → 同步 TaskbarCreated → reconcile_taskbar → RefCell panic`。离线匹配 PDB 的证据及两个无 ExceptionStream 的快照边界保留在前述失败记录；不把 CDB 的默认异常显示当作最终异常现场。
- 生产改动仅移除 `TaskbarCreated` 分支中的立即 `reconcile_taskbar` 调用。通知仍清除 `tray_present` 并记日志；启动时已经注册的 250-ms `TASKBAR_TIMER` 继续处理布局、主机重建和托盘恢复，避免在尚未返回的原生调用中再次借用同一任务栏。
- 未添加吞掉 panic 的恢复层、丢弃通知的 `try_borrow` 路径、新线程或消息队列框架。正常退出仍拆除本程序窗口并归还当前有效主机的保留空间。

## 红绿及诊断边界

实际回归命令（在独立工作树中，以外部 `CARGO_TARGET_DIR`、`--locked --offline -j 2` 运行）：

```text
cargo test --locked --offline -j 2 --test desktop_exit taskbar_created_during_native_reservation_change_recovers_and_exits -- --exact --nocapture --test-threads=1
```

私有假任务栏的按钮在 `WM_WINDOWPOSCHANGING` 回调中同步向生产控制器发送真正注册的 `TaskbarCreated`，使生产 timer/reconcile/SetWindowPos 调用链发生重入。没有切换输入桌面、发送系统缩放操作或重启 Explorer。

首轮使用生产 panic hook 的红例在约 3.17 秒内记录 `desktop.rs:880 RefCell already borrowed`，随后 `panic in a function that cannot unwind`，cargo exit 101。一次重复红例的私有假 shell 子进程在诊断转储采集阶段停滞，出现 0-byte dump；该次不记为通过，原因未证明，也不据此断言实际用户桌面的采集器存在同样停滞。

为使这一隔离回归有界，仅该测试子进程在 READY 后换用打印 panic 的 hook；不捕获 panic、不改变生产 hook 或生产错误路径。未修复生产源码的 `fix03-dpi-final-contract-red.log` 再次复现完全相同的两个 panic，测试失败；修复后 `fix03-dpi-target-green.log` 通过。回归同时等待托盘恢复，确认唯一可见任务栏窗口、按钮与监控窗口相邻无重叠，正常退出后窗口消失且按钮宽度恢复。

## 集成检查及独立审查

- 全目标检查：65 份 suite，**238 passed / 0 failed / 3 既有 ignored**；没有运行 ignored CPU 负载探针。
- 严格 all-targets Clippy、rustfmt 和工作树 diff check 通过。
- 测试开始时工作树代码已固定，随后只合入文档基线并提交。候选提交的两个 Git blob 与测试前记录完全一致：`src/desktop.rs` 为 `6f594464796599d6cacbbece968860ce48d206e4`，`tests/desktop_exit.rs` 为 `6d0096355a7b0536529619deff82b8e3f467f730`。不把当时测试 EXE 的构建身份冒称为候选的部署构建。
- [Spec](03-dpi-reentrancy/spec-review.md)：0 项发现；[Standards/FFI](03-dpi-reentrancy/standards-review.md)：0 项发现，均针对精确候选，只读审查。
- 十份原始日志/审查文件在 `E:/RIIR/TrafficMonitor-rs-notes`，[大小及 SHA-256 清单](03-dpi-reentrancy/raw-hashes.json)保留其身份；不把转储或用户目录材料复制进仓库。

## 仍未完成

隐藏 fixture 的等待上限不等于真实系统的五秒恢复证据。修复后的新冻结包必须另行协调真实缩放，观察同一进程/窗口的 120 → 144 DPI，并独立核查像素与退出。03 的通知区宽度条件、11/13 的相关实机条件及其他人工验收仍按各票保留；本修复不 resolve 03/11/13，不增加 23/48 的完成数。用户已恢复 150%，原测试进程已退出；没有自动重试实际缩放或 CPU 空闲观察。

## 专属合流复核（同日）

从clean integration `1c3938bf2a6a4c3cbcdd54fca5806fc4de8ff9b9` 以 `git merge --ff-only f00240b59b4832c82dfc86c3a9d68825846b08df` 合入，无冲突。最终提交含该精确基线；candidate `1216818c` 后只有本证据及三份子文件，`src/`、`tests/`、Cargo文件不变。两个候选blob与上方记录完全一致。

合并者逐项读取10份manifest原件的字节数及SHA256，全部匹配；重新汇总全目标日志65 suites得238 passed / 0 failed / 3 ignored，针对性final-contract red含相同RefCell / cannot-unwind、green为该精确测试1 passed / 0 failed；成功子进程输出被测试runner捕获，不将未打印的子进程诊断当缺失运行结论。两轴原始报告均0发现，Clippy日志成功。合入后 `cargo fmt --all -- --check`、工作树及本次提交范围 `git diff --check` 通过；没有重复suite、build、原生 / 系统 / CPU操作。

根另行完成修复后源码 `1216818cd928c51ff3401504d3e48cd8005a7cad` 的新包构建，外部目录 `E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-tools-1216818c-20261023/`，BuildID `0.1.0-1216818cd928-1792812223511`。本次记录时该包尚未launch，根正在独立核包并另协调用户；不能把该构建完成或本私有回归当真实DPI复测通过。旧d066实际crash / 原始dump及第二次私有production-hook诊断停滞记录保持，不据此声称所有原因已解决。03 / 11 / 13 / 37仍未resolve，所有Blocked by及23 / 48不变。
