# 56 tracing canonical合流与原六AC审计

2026-10-25。用户明确要求的tracing迁移优先作为独立批次完成。专属merger从clean canonical `ab9f30bedcfa3e2db7b9b0279f6b3dede49d12ef` ff-only合入根受测、源未变的 `6ec1a962f561b137ba47de4f815200ab0aa7afd9`。只补本Markdown收据/README/56闭票文档；没有新build/test、native、SAB/SCM/服务、当前输入桌面、系统主题/DPI、路由/TUN/网络或清理操作。

56父06/07/08均已resolved；本次按原六AC闭票，不改Status、Blocked by或AC正文。仅新增resolved56，现 **35/56（原主线31/48）**；52/54/55/43/10等保持原状态，52/54及Linux peer实现不在该批源码。AGENTS成熟依赖选择规则与规格补充保留。

## 根门禁与独立FIFO重汇

[根result](E:/RIIR/TrafficMonitor-rs-notes/tracing-root-6ec1a96-result.json)记录clean6ec于2026-10-25 10:29:13.1257271→10:34:23.0621733 UTC使用独占 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`；前后HEAD均6ec，afterStatus为空、sourceUnchanged=true。

| 检查 | 原命令 | Exit / log SHA256 |
| --- | --- | --- |
| fmt | `cargo fmt --all -- --check` |0；空log `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| strict all targets | `cargo clippy --locked --offline --all-targets -- -D warnings` |0；1216B `0188A9663F7339E860CEE7EDFD4E5B5EBCCB9A2A4D64AB7E9770D04FCC8B93EC` |
| full serial tests | `cargo test --locked --offline --all-targets -- --test-threads=1` |0；72,124B `80CD9F9BBCDCBC7FC0A1F64422D84B8034AD3B19F8FEA12D24BDAC8E406EB80B` |

合并者独立解析[原test log](E:/RIIR/TrafficMonitor-rs-notes/tracing-root-6ec1a96-tests.log)：case-sensitive Running/result FIFO及独立announced FIFO，逐harness核对passed/failed/ignored/measured/filtered。得到 **99 harness /461 passed /0 failed /7 ignored /468 announced**，measured/filtered均0、两个队列均空、无计数/配对错误。99行target/EXE/起止行/status/count与[根summary](E:/RIIR/TrafficMonitor-rs-notes/tracing-root-6ec1a96-summary.json)逐项一致。未叠加历史定向25项或重复child，7个既有ignored未冒充通过。全部log hash与result匹配。

## 固定源码、双审和依赖身份

原实施 `ec3b0146334d5d5313156d2da71f565a33ad0946`、合入canonical后受测 `783dd63e482a29527e06a32661b8cee40708a3f7`、作者final `851248c20930717ba17a2f29c91269316d6e9885`、staging6ec的八个声明组件blob一致。包含Cargo.toml/lock、diagnostics及pipeline、crashes、两个测试文件和diagnostics文档。原作者合并及staging快进均无手工冲突；根门禁后不改runtime。

6ec有1156个非Markdown Git树行，摘要 `5F81A0F865540D6C773A98F16AAB6A32F66D5B5EFA3166AD9AF5101C14F67506`由merger独立核准。算法：`git ls-tree -r`顺序，忽略大小写排除`.md`路径，UTF-8行以LF连接并保留末尾LF。本次MD-only child必须保持该摘要；tracked JSON/log证据属于此身份，不冒称与早期783整个非MD树相同。

[staging身份审计](staging-851248c.md) SHA `5538CBCBE1EE15C8FF489AA26A50EF4247FF51EBE9BD0F2E5E066112602379BE`、[783 manifest](manifest-783dd63.json)原作者字节SHA `E7EF6423862FE28E566FE8B80C8E2B0CED794095C510D28F191866333DD721D9`已核；11条记录、27个原始evidence路径及原树 `50e988d6a89b2d6de1338b879b9b1af5e9e47c6c`保持。原pre-commit manifest仍按其真实工作副本快照说明，不追认成当时不存在的commit。

独立[Spec review](E:/RIIR/TrafficMonitor-rs-notes/ticket56-spec-review.md)为零finding，SHA `54F64C80F8CB60DCEE0AB106D3AF6EFA30A7A4A76436C0E6C1F347E6697E4E5B`；[Standards review](E:/RIIR/TrafficMonitor-rs-notes/ticket56-standards-review.md)PASS0，SHA `3D5D816F8FC0103250E5645F67F7A11E047FE0FAF929F0C8FAFDD72069D40058`。本次再次hash匹配并按其固定baseab9→final851范围接受；新增MD审计不引入新的代码delta。

## 原六AC逐项

| AC | 证据与裁定 |
| --- | --- |
|1 tracing及成熟组件 | `RunLog::record(Event)`实际发出typed tracing事件，经每实例Dispatch/动态subscriber/schema Layer交给flexi原始Write/flush/explicit rotate；desktop/service/watchdog/maintenance沿用同一公共入口。不是只包一层tracing而继续旧writer。后端研究记录tracing-appender、rolling-file、file-rotate与flexi的实际适配差异，保留兼容facade及应用策略的理由明确，支持。 |
|2 字段/debug/语义 | 时间、level、version/build/run、PID/TID、module/operation/event/result、可选Windows错误码、token48/details256 Unicode及转义/truncated保持。持久化debug默认关闭，关键INFO/WARN/ERROR不受其过滤；实际正/负错误码、debug重开和关联字段fixture通过，无全局subscriber初始化竞争，支持。 |
|3 路径/轮转/保留 | 用户及机器root、四role与current-run path保持；默认1MiB/每role跨运行8份。flexi负责真实写入、重命名、轮转/本basename清理；应用只补完整行预测预算和跨basename角色目录，按明确三数字运行编号识别新旧日志、保留无关文件/目录/链接及进程内活跃current path。真实4KiB、1/2/3份、多运行/并发实例及容量错误回归通过，支持。 |
|4 退出/失败/崩溃 | 每事件同步写入/flush完成后receipt才确认，缺receipt不能确认关键事件；原生OutputIo错误保留，故障后不依据不确定状态再确认成功。normal_exit先成功记录再更新marker，Drop不补正常标记，旧run不清新run。panic/native/dump失败/缺失与build/run/log关联既有fixture保持；最小独立紧急I/O避免依赖故障线程可能持有/毒化的sink锁，原因明确，支持。 |
|5 兼容/许可证/锁文件 | Cargo精确锁tracing0.1.44、tracing-subscriber0.3.23、flexi_logger0.31.8及必要feature，避免后续flexi的更高MSRV。Windows图新增13包、完整锁图新增28包许可证记录均MIT或MIT/Apache-2.0；已安装Rust1.85.0实际执行locked lib+bins检查，非只看声明。Win32/角色/权限策略未夹带更改，支持。 |
|6 真实边界/双审/根gate | 真实独立文件与public诊断10项、unit错误receipt/role3项、crash6项+1ignored、machine1、private menu-exit2及runtime finish3项构成25 selected/1ignored；字段/failure/debug/rotation/crossrun/concurrency/role/exit均有记录。相同组件上1.85/selected strict/fmt、两轴PASS及现99目标461/0/7根gate共同补齐，支持。 |

## 明确保留的实现边界

tracing精确0.1.44、subscriber精确0.3.23（std/registry）、flexi_logger精确0.31.8（关闭默认feature）；[docs/diagnostics](../../../../docs/diagnostics.md)及[研究](E:/RIIR/TrafficMonitor-rs-notes/tracing-backend-selection-20261025.md)说明为何fmt Layer/自动轮转不能承担完整错误契约。原始同步writer/显式rotate返回实际错误；`Criterion::Size(u64::MAX)`只使stock自动阈值不可达，应用在自己的完整事件预算达到前调用已检查的rotate，不复制通用轮转实现。

同步I/O可能阻塞；没有异步queue接收后丢失的成功确认。部分写入/flush/rotate/清理出错可已产生部分文件可见性，但返回失败且writer停止确认后续事件。flush仅延续OS写入确认，不冒称sync_all/断电持久性。write/flush注入使用真实隔离文件上的test-only阶段seam，不是物理磁盘满或设备flush实测。

新current文件名 `<role>-<run>_rCURRENT.log`和 `_r<number>`轮转段是有意变化；`RunLog::path()`返回真实路径，crash reader同时支持历史 `<role>-<run>.log`。运行marker、构建关联与旧证据不按新名字回写。应用跨运行角色保留是后端单basename能力的具体缺口；活跃路径目录只保护本进程RunLog，不新增跨进程租约或宣称跨进程锁定已验。

许可证审计含所有28新增锁图元数据；非Windows目标只有声明核对，不当作其目标编译。当前Windows x64 Rust1.85编译/private fixture不替代Windows10/11双系统实机、release符号归档或新SCM/SAB/TUN/当前桌面验收。

## 其余工作与历史

原06/07/08实现/raw/冻结包、first-batch453成功门禁、所有0b/3c/d91/9fd失败及probe15撤回/26/27更正均保留，未覆盖。此次新6ec gate独立验证改变后的诊断源码，不借旧453结果宣称已验新管线。52/54实现及Linux peer准备组件继续独立推进；55 actual System变化/20/19/10、43七AC/42/41/10、10真实TUN AC3及其他未完成票仍按原记录，不因日志迁移自动完成。没有新增ticket claim、清理、归档、暂停或物理操作授权。
