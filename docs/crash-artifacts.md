# 崩溃材料与符号

桌面程序在用户数据和本次运行日志初始化后安装进程级处理器。主界面的“运行与崩溃材料”显示本次运行编号、构建标识、日志和异常材料位置；“打开日志目录”可进入其中的 `crashes` 目录。安装结果写入本次日志的 `crashes/install` 事件，失败不阻止基础界面启动。

每次成功接受的事件具有独立的 `角色-运行编号-PID-序号` 标识。创建使用排他方式，已有事件不会被下一次运行覆盖。目录布局为：

```text
logs/crashes/
  desktop-<run>-<pid>-<sequence>/event.txt
  dumps/desktop-<run>-<pid>-<sequence>.dmp
```

`event.txt` 包含版本、构建、运行、进程和线程、程序位置、日志路径、转储路径及事件来源。它先持久化 `dump_status=attempting`，再调用真实的 `MiniDumpWriteDump`，并在文件落盘后追加结果。字段以最后一条为准：

| 状态 | 含义 |
| --- | --- |
| `written` | API 成功且转储文件 `sync_all` 成功 |
| `failed` | 创建、原生写入或落盘失败；`failure_stage` 和 `failure` 记录具体阶段及 OS 错误或 HRESULT |
| `attempting` | 尚未确认完成；不能仅凭目标文件存在认定成功 |
| `incomplete` | 后续健康启动发现先前尝试未完成 |
| `missing` | 后续健康启动发现先前声明写入的转储已不存在 |

正常启动和每次事件完成后维护保留数量，默认最多 16 次事件，删除旧记录时同步删除其对应转储。正在写入、排他打开的记录不参与清理；删除失败会留下材料，数量上限不是磁盘故障下的保证，也不是字节配额。仅处理本角色的已识别事件，不递归删除目录或清除无关文件。服务使用同一个 `CrashConfig` / `install` 接口，传入安装时指定的机器级诊断目录、`service` 角色及自己的运行日志；它不使用桌面用户设置目录。

## 捕获范围

| 情况 | 材料和边界 |
| --- | --- |
| Rust panic | panic hook 记录字符串消息、源文件和行号。转储是进程快照，不包含伪造的原生异常或宣称为 panic 位置的异常栈；源位置由文本记录提供。保留原 panic 行为，捕获后继续的 `catch_unwind` 也会产生事件，不能将其称为进程退出。 |
| 到达顶层过滤器的未处理原生异常 | 复制故障线程的 `EXCEPTION_RECORD` 和 x64 `CONTEXT`，转储包含故障线程异常流；不继续执行故障指令。只保留首条异常记录，不保留链接记录指针。调试器拦截的异常不属于此路径。 |
| 直接 abort、Windows fail-fast、强制结束、断电、严重内存/堆栈损坏或资源耗尽 | 不承诺应用转储。没有正常退出记录仍然只表示“上次未记录正常退出”，不臆测异常类型。 |

产品仍然只有桌面和服务两个进程。转储由各进程预先启动的线程串行执行，避免在 Win32 过滤器中调用普通日志、UI、堆分配通道或 `DbgHelp`。原生回调只复制预分配槽、发信号并最多等待 10 秒。超时后槽不再复用，即使工作线程稍后完成也不会使 Windows 指针失效；嵌套或并发事件在槽占用时跳过，计入 `skipped_busy` / `skipped_busy_total_at_completion`。该路径是有限的尽力捕获，不能保证已损坏进程的 I/O、加载器和工作线程继续运行。

复制的异常上下文仅包含固定大小的 x64 `CONTEXT`，明确清除 `CONTEXT_XSTATE` 扩展位，保留架构位；不宣称保存了结构之外的 AVX/XSTATE。微软要求带 XSTATE 的上下文使用额外初始化和空间，本实现不引用原故障线程的扩展缓冲区。[InitializeContext 说明](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-initializecontext)

## 保存对应符号

release 配置为 `debug = 2`、`strip = "none"`。分发之前保存**同一次构建产出的 EXE 和 PDB**；后续重新构建即使 Git 提交相同也不能替代。`BUILD_ID` 用于查找，真正的精确匹配依据是 EXE 中的 CodeView GUID/age 和 PDB GUID/age。

构建脚本追踪实际 Git HEAD、当前分支 ref（包括 linked worktree 共用仓库的位置）及 packed-refs，也追踪 src/examples/tests 和嵌入的帮助文本。提交更新或实际编译输入改变会更新构建标识；没有变化的增量构建保持标识。`tools/verify-build-id.ps1 -OutputRoot '<新的临时目录>'` 用 linked worktree 连续构建验证这些行为，不执行 clean。此策略依据 Cargo 对显式输入的更改检测；以后新增编译时嵌入文件也应加入输入清单。[Cargo 更改检测](https://doc.rust-lang.org/cargo/reference/build-scripts.html#change-detection)

`tools/archive-symbols.ps1` 复制产物后用 LLVM 检查保存副本的 GUID/age、x64 类型和嵌入构建标识，生成包含版本、构建、角色和 SHA-256 的 `manifest.json`。已有归档拒绝覆盖；验证失败不会生成成功 manifest。`declared_profile` 是调用方提供的构建配置，`archive_rustc` 是归档时工具链版本，不冒充从二进制提取的编译器信息。桌面、服务和验证进程共用此约定：`<归档目录>/<build_id>/<role>/`。

```powershell
$ErrorActionPreference = 'Stop'
cargo build --release --bins --example crash_probe
$build = (& ./target/release/examples/crash_probe.exe build-info).Trim()
./tools/archive-symbols.ps1 -Executable ./target/release/TrafficMonitor-rs.exe -Pdb ./target/release/TrafficMonitor_rs.pdb -BuildId $build -Role desktop -DestinationRoot '<持久符号归档目录>'
```

服务构建使用其实际 EXE/PDB 文件名和 `-Role service`。`-ReadObj` / `-PdbUtil` 可指定 LLVM 工具位置；默认使用本机 `D:/LLVM/bin`，无需把工具放进产品目录。归档失败时保留原构建输出，不能把未验证的配对当作已完成。

## 可重复的受控验证

`cargo test --test crash_artifacts` 在独立的自有测试子进程中验证 panic、软件原生异常、真实转储目的地创建失败、跨运行不覆盖、缺失/未完成状态和保留数量。测试通过 public `install` 接口和最终文件观察结果，不模拟 Win32 转储成功。

`examples/crash_probe.rs` 是一次性验证工具，不是安装产品或第三个产品进程。它要求显式的诊断根目录，不加载用户设置。release 验证流程：

```powershell
$ErrorActionPreference = 'Stop'
$build = (& ./target/release/examples/crash_probe.exe build-info).Trim()
./tools/archive-symbols.ps1 -Executable ./target/release/examples/crash_probe.exe -Pdb ./target/release/examples/crash_probe.pdb -BuildId $build -Role probe -DestinationRoot '<持久符号归档目录>'
./tools/verify-crashes.ps1 -Probe ./target/release/examples/crash_probe.exe -OutputRoot '<新的临时验证目录>' -ProbeArchiveManifest '<符号归档>/<build>/probe/manifest.json'
```

验证脚本拒绝管理员令牌，限制子进程等待时间，仅在超时时结束自己创建的 PID。失败注入只把测试目录的 `dumps` 路径变成普通文件，不破坏原版或其他程序。脚本保存真实退出码、文本记录、哈希和结构检查结果。`inspect-dump.py` 检查目录边界、模块列表、线程栈与上下文、原生异常码/TID，以及主模块 CodeView 与归档符号的匹配；它不冒充 WinDbg 的符号化栈检查。

`scripts/smoke-crashes.ps1` 启动自己的桌面 PID，检查诊断按钮和弹窗文本后发送正常退出命令。含任务栏功能的构建应独占该次实际任务栏验证时段；脚本不重启 Explorer。
