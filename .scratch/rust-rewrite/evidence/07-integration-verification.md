# 07 独立合并与集成验收

2026-10-15，独立 merger 在干净的 `codex/rust-rewrite` / `ee4663b2718b921dc9c6bff2711497aa9c39a8c1` 上审查候选 `885dcdc628592658173cf853f3a9f9419a18ca52`，以 no-ff 合并提交 `0487d4260857c17efe98f7ed519a935cf302eb85` 集成。下列构建和检查对应此合并提交；后续证据文档提交没有重新归属这些二进制。

## 独立审查

- 原生过滤器只读取本次回调的 Windows 指针，先复制固定 `EXCEPTION_RECORD` / 对齐的 x64 `CONTEXT`，清除链接记录指针和未拥有的 XSTATE 扩展位。架构位保留。worker 的本地 `EXCEPTION_POINTERS` 只指向进程持有的槽；`ClientPointers=false`，故障 TID 与 worker TID 分开处理。
- `IDLE → WRITING → READY → DONE` 的 acquire/release 所有权交接为单 producer/worker 排他访问；等待失败或超过 10 秒不再释放槽，后续事件无法覆盖仍被 DbgHelp 读取的数据。工作线程串行调用 DbgHelp。专用线程、同进程尽力捕获和 XSTATE 空间要求与 [MiniDumpWriteDump](https://learn.microsoft.com/en-us/windows/win32/api/minidumpapiset/nf-minidumpapiset-minidumpwritedump)、[InitializeContext](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-initializecontext)、[异常信息](https://learn.microsoft.com/en-us/windows/win32/api/minidumpapiset/ns-minidumpapiset-minidump_exception_information) 的 API 约束一致。
- Rust panic 明确记录文本来源并保存进程快照，不伪称为原生故障栈；native 事件包含复制的故障上下文。先持久化 attempting，再记录真实 API/flush 结果；健康维护可标识 incomplete/missing。唯一命名与保留维护由实际子进程测试覆盖。
- BUILD_ID 追踪 linked worktree 的真实 Git ref、HEAD、packed-refs，以及 src/examples/tests、嵌入帮助/项目信息等实际输入。符号归档检查保存后的 EXE/PDB GUID/age、构建标识及 SHA-256。

未发现阻止合并的问题。未宣称直接 abort、fail-fast、强制终止或严重损坏均可捕获，也未宣称完成 WinDbg 符号化栈分析。

## 集成检查

命令局部设置 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`，没有修改全局配置或执行 cargo clean。

- `cargo fmt --check`：[日志](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/07-integration-fmt.log)。
- `cargo test --all-targets`：32 passed，0 failed，1 ignored；ignored 是由父测试显式启动的自有 crash_probe：[日志](07-integration-tests.log)。
- `cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`：[check](07-integration-check.log)、[Clippy](07-integration-clippy.log)。
- `cargo build --release --bins --example crash_probe`：[日志](07-integration-release-build.log)。实际 BUILD_ID 为 `0.1.0-0487d4260857-1792057619604`，含当时 HEAD。
- `tools/verify-build-id.ps1` 在新 linked-worktree fixture 验证提交推进但 HEAD 文件不变、未改输入保持 ID、只改 example/嵌入文档更新 ID：[结果](07-integration-build-id.json)。另对同一 fixture 执行 `git pack-refs --all`，确认分支无 loose ref，再空提交创建 loose ref；不清理 target，构建 ID 正确匹配新提交：[结果](07-integration-packed-refs.json)。

## 本次 release 实物

普通令牌 `elevated=false`，只启动无 UI 的自有 probe：normal PID 46824 退出 0，无异常材料；panic PID 26896 退出 101，written；native PID 14936 退出 `0xE0420001`，written；dump-failure PID 36184 退出 101，failed/create，OS error 3。后续正常运行未改变此前 panic/native 记录与转储的 SHA-256：[结果](07-integration-probes.json)。

原生 dump 故障 TID 8132，固定异常 CONTEXT 1232 bytes，XSTATE 位为零，故障线程栈 7816 bytes。dump 主模块 GUID `{567DDC59-2DFA-4E17-915D-408093369623}` / age 1 与本次保存的 probe EXE/PDB 一致：[native](07-integration-native-dump.json)、[panic](07-integration-panic-dump.json)。panic dump 不包含原生异常流。

本次精确桌面/probe EXE、PDB 及 LLVM 输出均保存在 `E:/RIIR/TrafficMonitor-rs-notes/ticket07-integration/symbols/0.1.0-0487d4260857-1792057619604/{desktop,probe}/`，原始 dump 在 `E:/RIIR/TrafficMonitor-rs-notes/ticket07-integration/probes/`。哈希及身份见 [桌面 manifest](07-integration-desktop-symbols.json)、[probe manifest](07-integration-probe-symbols.json)。将本次桌面 EXE 配本次 probe PDB 的独立反例被拒绝，未产生成功 manifest：[记录](07-integration-mismatch-rejection.txt)。实现者此前的 d9559e9 构建归档仍对应其原标识，不冒称本次合并提交。

本次未进行真实桌面 UI smoke；诊断入口已有候选 [UI 证据](07-diagnostic-ui.json) 与静态复核支持。本次没有 ICMP/外部下载，没有操作 Explorer、系统 DPI 或安装服务。07 验收满足，Progress 保持 resolved；08 的服务产物需用本次 BUILD_ID 修复重新构建和归档。
