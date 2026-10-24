# Spec review — PASS，0 项发现

只读审查固定 `1c3938bf2a6a4c3cbcdd54fca5806fc4de8ff9b9...1216818cd928c51ff3401504d3e48cd8005a7cad`，单提交、两文件。工作树 clean；候选 blobs 为 `6f594464796599d6cacbbece968860ce48d206e4` / `6d0096355a7b0536529619deff82b8e3f467f730`。没有运行 build/test/native/UI。

以下路径相对 `C:/Users/ctrls/.codex/worktrees/fix03-dpi-reentrancy/TrafficMonitor-rs`，行号属于该冻结候选。

- **恢复没有被丢弃。** 03票:3、40–42 要求自动恢复、5秒、唯一窗口和诊断。`src/desktop.rs:2327–2340` 仍清除 `tray_present` 并记录通知；`2048–2050` 的250ms timer与 `2452–2458` 分发不依赖这次通知。`878–955` 每次重新测量/恢复布局，借用释放后重加托盘；恢复失败仍在 `923–938` 记录 pending/原因。删除同步递归符合实际 `WM_TIMER→SetWindowPos→TaskbarCreated→borrow_mut` 保存栈，没有新增功能或吞掉恢复需求。
- **回归与故障链相符。** `tests/desktop_exit.rs:81–94` 从真实 `WM_WINDOWPOSCHANGING` 回调同步发回生产 controller；`485–498` 改变私有父窗后进入生产 timer，并确认发生重入。`499–521` 检查唯一可见 child、按钮/视图相邻及父边界；`745–759` 检查退出后无child且按钮空间恢复。既有 `794–816` 继续要求成功返回、normal marker和正常退出日志，覆盖03票:41、43。测试hook只替换dump生成，不捕获panic；外部 final-contract-red 明示原源码的 RefCell/cannot-unwind，target-green通过。
- **边界保持。** 现有 environment handlers (`src/desktop.rs:2487–2501`) 未改变；本次实际证据未给出它们的同步重入触发，不据假想扩展发现。规格:79–85的关键错误记录及正常退出行为未被削弱。

**验收限定，不是新增缺陷：** fixture的 `wait_until` 上限为10秒 (`tests/desktop_exit.rs:100–108`)，不能证明03票:40的真实5秒门槛，也不是实际OS DPI过渡。03票:39–44、11票:20/24及README:58–60的未完成状态必须保留。ADR0005:3要求自行管理原生布局/生命周期；GLOSSARY:23–25区分任务栏和托盘，本修复未以托盘替代嵌入。

父任务报告最终238 passed/0 failed/3 existing ignored、strict Clippy/fmt/diff通过；本人只查阅现有focused red/green和Clippy日志，未重复执行。结论仅接受窄重入修复，不关闭03/11/13或实机验收。
