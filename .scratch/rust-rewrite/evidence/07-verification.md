# 07 崩溃材料验收记录

日期：2026-10-15。独立分支 `codex/ticket-07-crashes`，起点 `1ff32b09a99540b711b6178317fa7be5d5adbf0a`；交付前已合入集成分支 `cde3b3690ad717b8728dbe68f9ad121aed03fbad`（含 02、04、47 与代理修正）。操作只涉及 Rust 版的自有测试/桌面进程，没有运行、崩溃注入或改动原版程序，没有服务安装、WER 注册表修改或 Explorer 重启。

## 测试过程

使用已确认的公共边界：生产 `crashes::install(CrashConfig)`、自有子进程的退出状态和公开产物格式、原生诊断入口、精确 EXE/PDB 归档。TDD red/green 按切片完成：

1. panic 测试先因缺少 `crashes` 接口失败，随后真实 panic hook + dump worker 通过。
2. 原生 `RaiseException(0xE0420001, EXCEPTION_NONCONTINUABLE)` 先无材料失败，加入顶层过滤器、拥有副本的上下文交接后通过；检查异常流代码与故障 TID。
3. 真实转储目的地失败先没有失败状态，独立 `dumps` 子目录与明确错误记录后通过。没有模拟 Win32 成功结果。
4. 第二次运行先因事件 ID 碰撞没有第二份材料；排他创建及序号处理后通过。随后同一次运行的四次 caught panic 在配置上限 2 下只保留最后两组记录/转储，不删除无关文件。
5. 未完成及转储缺失状态测试先缺少 `missing`，加入健康启动检查后通过。
6. 实际 x64 异常上下文携带 XSTATE 位，但本模块只复制固定 CONTEXT；新增转储级测试先读到 `0x40` 而失败。现明确去除此扩展位并保留 AMD64 位，测试通过，避免宣称/读取未拥有的扩展缓冲区。

最终合并后 `cargo fmt --check`、`cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、`cargo test --all-targets`、release 桌面及 probe 构建均成功。共 32 个测试通过；1 个被标记 ignored 的 `crash_probe` 仅由父测试作为受控子进程显式执行，不是未做验收。见 [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/07-fmt.log)、[check](07-check.log)、[clippy](07-clippy.log)、[tests](07-tests.log)、[build](07-build.log)。一度遇到 C 盘 OS error 112，空间由其他已完成工作树归档释放后重试通过；本票没有通过 clean 隐藏构建关联问题。

## release 原生验证

实际命令见 [使用文档](../../../docs/crash-artifacts.md) 和 `tools/verify-crashes.ps1`。使用 ordinary token（`elevated=false`），Windows 11 x64；release 默认 unwind，未启用 `panic=abort` 特殊配置。

本次最终构建标识 `0.1.0-d9559e9df919-1792056402006`，已在实际 linked worktree 中验证它包含构建时 HEAD `d9559e9df919`。所有代码修正已提交后才生成此 release；精确产物另由哈希和 PDB 身份固定。

| 验证 | 子进程 PID / 退出码 | 结果 |
| --- | --- | --- |
| 普通启动/退出 | 35008 / 0 | 无伪造的异常材料 |
| Rust panic | 17356 / 101 | 独立 `rust_panic` 记录；消息、位置、运行/构建一致；dump `written` |
| 原生不可继续软件异常 | 47732 / -532545535 (`0xE0420001`) | 独立 `native_exception`；故障 TID 3680；dump `written` |
| 转储创建失败 | 44544 / 101 | metadata 可写，唯独 dumps 路径被测试改成普通文件；`failed/create`，OS error 3，无 `written` |
| 后续正常启动 | 自有新 probe | panic/native 记录及转储的 SHA-256 前后一致 |

原生 dump 的流目录边界、模块列表、线程列表、异常流均通过检查。故障线程栈 6024 bytes；异常 CONTEXT 1232 bytes，XSTATE 位已清除；线程列表上下文 1663 bytes 是 DbgHelp 自行采集的信息。主模块 GUID `{3336C305-F80E-4266-BF3F-74DEC7E7C5D2}`、age 4 与已保存 probe EXE/PDB 一致。panic dump 明确是无原生异常流的进程快照，不将其工作线程快照称为 panic 源栈。详见 [probe 结果](07-probes.json)、[native dump](07-native-dump.json)、[panic dump](07-panic-dump.json)。

原始材料保留在 `E:/RIIR/TrafficMonitor-rs-notes/ticket07-probes-provenance`，未把 minidump 二进制提交到 Git。release probe EXE SHA-256 为 `C9C9634C3F44CDF3FBE1BC92A8D2FEC3A0553BE91E518BBCD3D15E5AFDE936A1`。

## 产物与符号

精确 EXE/PDB 副本及 LLVM 输出保存在：

`E:/RIIR/TrafficMonitor-rs-notes/ticket07-symbols/0.1.0-d9559e9df919-1792056402006/{desktop,probe}/`

桌面与 probe 的 GUID/age 和 EXE/PDB SHA-256 分别保存在 [桌面 manifest](07-desktop-symbols.json)、[probe manifest](07-probe-symbols.json)，与上述精确归档对应。

LLVM 23.1.2 的 `llvm-readobj --coff-debug-directory` 与 `llvm-pdbutil dump --summary` 比对保存副本的 GUID/age。故意将桌面 EXE 与 probe PDB 配对时归档器拒绝，且没有写出成功 manifest：[拒绝记录](07-symbol-rejection.txt)。服务复用相同归档脚本的 `service` role、release 符号配置和模块接口；具体服务产物由 08 构建后归档，不声称本票已经测试了尚未合入的服务二进制。

未运行 WinDbg/cdb，未宣称已经完成符号化故障栈检查；本票已验证实际 dump 的结构/上下文、真实故障代码，以及它与精确保存的 EXE/PDB 身份匹配。

## 诊断入口与限制

`scripts/smoke-crashes.ps1` 在合入 02/04/47 后的自有 release 桌面上验证按钮、弹窗和正常退出，PID 9864，退出 0。弹窗包含真实本次运行编号、构建、日志、异常目录、16 次事件上限及状态说明，主窗口同时显示任务栏已附着：[UI 记录](07-diagnostic-ui.json)。时段与 03 协调独占，结束后已释放，未与其他任务栏测试竞争。

## 增量构建关联回归

集成反馈指出 Git branch ref 变化但 worktree `HEAD` 文件不变时，旧 build.rs 不会重跑。使用 `tools/verify-build-id.ps1` 在临时新仓库的 linked worktree 中运行真实构建脚本，不清理 target，先得到了明确失败：`0.1.0-0068b31b03d7-1792056006308` 对应旧提交，而实际 HEAD 是 `052c84866b92`。没有用手动 clean 代替修复。

修复追踪 `git rev-parse --git-path HEAD`、当前 symbolic-ref 对应的实际 ref 路径及 packed-refs；packed ref 转为 loose ref 时追踪其既存父目录。另补 examples、tests 和两个 `include_str!` 编译输入。回归结果：[green](07-build-id-green.json)。empty commit 后 ID 更新；同一输入再构建 ID 保持；只改 example 或嵌入 help 文本时 ID 更新；HEAD 文件哈希不变，所有步骤未 clean。随后此真实工作树在合并提交后无 clean 构建同样嵌入正确的 `d9559e9df919`。

默认上限为 16 个完成/可维护事件，启动与长运行期间均执行清理；IO 失败或正在写入的事件不作强删。原生回调拥有固定副本、等待有界；超时后槽不再复用。并发/嵌套事件可能跳过，计数记录其发生，不保证严重损坏、fail-fast、直接 abort、强制终止等都可转储。没有材料且没有正常退出记录时仍沿用 06 的“上次未记录正常退出”。完整边界见 [文档](../../../docs/crash-artifacts.md)。
