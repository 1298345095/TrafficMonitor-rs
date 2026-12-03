# 运行诊断管线

桌面、采集服务、watchdog 和维护程序通过 `diagnostics::RunLog::record(Event)` 同步记录需要检查结果的事件；普通 `log::warn!` / `error!` 等事件通过应用的 `log::Log` 路由接入。两类入口共用字段格式和 flexi_logger 文件 writer，`record` 直接返回写入结果。默认记录 INFO/WARN/ERROR，持久化的详细调试开关控制 DEBUG/TRACE。

进程首次创建 RunLog 时安装一次全局 `log::Log` 路由。桌面、服务与 watchdog 位于各自进程；同一进程的后续 RunLog 共用路由，各自保留独立 writer、运行编号和动态等级开关。如果进程已安装其他 logger，初始化返回 `AlreadyExists`，不会创建本次日志或修改运行标记。

`RunLog::enter()` 返回当前线程的作用域 guard，退出或 unwind 时恢复之前的 run；guard 不能跨线程移动。路由只向当前作用域写入，未进入作用域的线程不记录普通事件。`LogContext::current()` 捕获可克隆的运行上下文，worker 内调用其 `enter()`；WinUI STA 沿用这一传递方式。`std::thread` 不会自动继承上下文。全局最大等级只放行到 TRACE，各 run 再独立应用持久化的详细调试开关，避免一个 run 的选择影响另一个。

保留一行 `key=value` 格式、字段顺序、`operation`/`event` 同义字段、原生 Windows 错误码及构建/运行/进程/线程关联。module/operation/result 保留原有 48 字符 token 策略；details 仍最多 256 个 Unicode 字符，转义控制字符并写出 `truncated`。原有诊断脚本仍可搜索 `module=... operation=...`。禁止向日志提供包内容或凭据。

普通 log 事件默认使用其 target 作为 module，operation/event 为 `log`，result 为 `observed`；显式同名字段可以覆盖默认值。消息与 `log` 的稳定 `kv` 字段合并进 details，再统一截断与转义；`windows_error` 的数字值单独保留。`error:% = error` 使用 Display（也支持 Error trait 对象），`state:? = state` 使用 Debug。无需启用 `kv_std`、serde 或其他键值序列化 feature。例如：

```rust
log::warn!(target: "rendering", error:% = error, dpi = 144_u32;
    "previous frame retained");
```

## 文件与边界

用户根和机器根的选择、四种角色及各自的 `last-<role>-run` 标记未改变。当前文件采用后端命名 `<role>-<run>_rCURRENT.log`，轮转段为 `<role>-<run>_r00000.log` 等；`RunLog::path()` 在运行中保持稳定，并传给崩溃材料关联。消费方应使用该实际路径或材料中的 `log_path`，而不是自行拼接历史文件名。保留目录同时识别历史 `<role>-<run>[.<segment>].log`，只清理已识别的三个数字段运行编号；角色前缀的用户文件、目录和链接不属于日志清理。

默认每文件 1 MiB、每角色跨运行最多 8 个文件（含当前文件）。完整事件写入前检查预算，超限先调用后端的显式轮转；不拆开一条事件。后端维护本运行的轮转段，应用只补充跨运行的角色预算。进程内同时打开的当前文件有小型所有权目录保护；预算全被当前运行占用时，新运行返回错误，不删除活跃路径或替换运行标记。该目录只保护本进程的 RunLog，并非跨进程租约；未新增跨进程锁定策略。

## 写入与退出

writer 使用同步 Direct 模式，清理也同步执行。没有异步队列、日志 worker、丢弃模式或隐藏的退出队列；调用者可能因文件系统 I/O 而阻塞。`record` 在实际写入、flush 和必要清理完成后直接返回 `io::Result`。`FlexiLoggerError::OutputIo` 保留原始 `io::Error`，包括 `raw_os_error()`。普通 log 宏不能返回 I/O 错误；其写入失败会使同一 sink 拒绝后续事件，因此 `normal_exit` 也不能确认成功。路由的 `flush` 没有待处理的队列或缓冲，每个事件已由 sink 同步 flush。

写入、flush、显式轮转或清理失败会返回错误；出现这些故障后，此 writer 拒绝后续事件，避免依据不确定的部分写入或文件状态继续确认成功。事件可能已部分或全部可见而返回错误，这不构成持久化成功确认。`normal_exit` 只有在退出事件成功后才更新标记，且 `Drop` 不代写正常退出。flush 保留原来的 OS 写入确认语义，不承诺 `sync_all` 的断电持久性。崩溃材料的独立 `event.txt`/dump 流程仍使用其原有 `sync_all` 和明确结果状态。

崩溃紧急 manifest 保留最小独立 I/O：故障线程可能正在持有或已毒化日志 sink 锁，预启动转储线程不能依赖该锁完成工作。原生回调本身仍只复制预分配上下文并通知 worker，不在回调中记录普通日志、格式化或文件操作；未处理异常、panic、材料缺失和未记录正常退出继续按原有语义区分。

## 组件选择

| 能力 | 采用组件 | 具体适配原因 |
| --- | --- | --- |
| 普通事件与键值字段 | log 0.4.35，仅 std/kv | 标准宏及键值访问替代 tracing/Subscriber；复用已有传递依赖版本 |
| run 关联与过滤 | 小型应用 `log::Log` 路由 | 默认 facade 不提供 run/线程作用域；保留嵌套恢复、worker 传递和每个 run 的动态过滤 |
| 文件 writer/轮转/本运行清理 | flexi_logger 0.32.0，关闭默认 feature | 原始 `ArcFileLogWriter` 的 `Write`/`flush` 和显式 `rotate()` 返回错误，由 crate 实际打开、写入、重命名、轮转及清理文件 |

flexi 的自动轮转根据已有长度判断，会消费轮转错误；普通 `LogWriter::write` 路径也不适合作为完整错误边界。因此配置 `Criterion::Size(u64::MAX)`，由应用在较小预算达到前调用已检查的显式 `rotate()`；没有复制 crate 的轮转实现。独立运行 basename 下的跨运行角色预算不在其单 basename 清理能力内，保留最窄的角色目录策略。

评估过 tracing-appender 0.2.5：只有时间轮转，NonBlocking 的队列接收/flush 也不确认文件成功。rolling-file 0.2.0 的自动大小检查允许超限且会消费 rollover/删除错误。file-rotate 0.8.0 允许分割记录，文档明确某些旋转失败可丢弃写入，均不适合替换本契约。依据：[log 全局 logger](https://docs.rs/log/0.4.35/log/fn.set_logger.html)、[log kv](https://docs.rs/log/0.4.35/log/kv/index.html)、[flexi writer](https://docs.rs/flexi_logger/0.32.0/flexi_logger/writers/struct.FileLogWriter.html)、[tracing-appender rotation](https://docs.rs/tracing-appender/0.2.5/tracing_appender/rolling/struct.Rotation.html)、[file-rotate 文件系统错误](https://docs.rs/file-rotate/0.8.0/file_rotate/#filesystem-errors)。

依赖声明和实际解析版本以 workspace `Cargo.toml`、`Cargo.lock` 为准；当前已升级到 flexi_logger 0.32.0，早期固定 0.31.8 时的 Rust 1.85 验证不代表当前依赖图。发布继续保留所用依赖的上游许可证和 notice。
