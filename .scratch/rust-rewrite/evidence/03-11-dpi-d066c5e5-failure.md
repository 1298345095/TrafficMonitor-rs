# 03 / 11 新包真实 DPI 失败与恢复（用户日期 2026-10-23）

本次为普通缩放下拉恢复可用后，根协调器与用户配合执行的真实系统缩放观察。日期按用户 America/Los_Angeles 的2026-10-23记录；原始 UTC 为2026-10-24，以下照录。专属合并者只读取既有证据、核对哈希并整理文档，没有构建、原生调用、CPU查询或桌面操作。

## 精确新包身份

新双 EXE 生产源码为 `d066c5e5aea9637834e4e26046408bd146d5ff50`，source tree `d3d98f39fa3ddeefddf63c6bd0a0ad5ae7820dee`，BuildID **`0.1.0-d066c5e5aea9-1792810720730`**。这次确实重建了双 EXE；observer / manual 工具来源仍为 `23609f7daa6f882d712192f554a0e7129065a46c`，不把旧包或当前文档 HEAD 冒称本次源码。

外部包目录为 `E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-tools-d066c5e5-20261023/`，`receipt.json` SHA256 为 `1252310fbbd92b47323b3900379a03948e422c47eb649a53b0954122b3a11dd6`。专属合并者逐一读取并核对以下 EXE/PDB、source ZIP 与完整包 ZIP，均与 receipt 一致：

| 产物 | SHA256 |
| --- | --- |
| skin_desktop_probe.exe | A314E68475484B0B6D6A69BF6B77698F3DCECB58CFE09079D430DD5F7CE25516 |
| skin_desktop_probe.pdb | F2C2CE045724C4BB2841E23D6914E94C00360033D017517ABCD6B9B146028A0F |
| process_details_acceptance.exe | E5EC44BCC0BA0D2F6CFD9F4A4DCD31F96CEB9019573379DEA5B4DE3E1675A57F |
| process_details_acceptance.pdb | B2CFAE17EC12D3F53668C7DC725892A1A627146A593EAAF6EA37DBEE88C012A8 |
| source-d066c5e5.zip | 8fa2ea958b808a11813793d22d5edebc80e79f3ba6d78b9336f2b56d0a9257b4 |
| manual-dpi-tools-d066c5e5-20261023.zip | d4d3087b0bf5611c50dda78a91c50a3333a56c2277f0a897b662fe0623835637 |

## 真实观察与失败边界

- **03:02:17.1860547Z READY**：详情 PID6556 / HWND199400、任务栏 PID2904 / HWND199532 均144 DPI，原缩放150%；observer PID24788就绪。
- 用户切到125%后，协调器 `03:02:50.7506981Z` 在相同 PID/HWND 记录详情 **120 DPI**，任务栏仍 **144 DPI**。这只证明详情发生了真实过渡，未形成双窗口120 DPI稳定基线。
- 详情 `manual-dpi.jsonl` 有156个非空JSON行，其中154个原生窗口观察：144次144 DPI、10次120 DPI；同一详情HWND，数据为合成行。taskbar observer 的137行 recovery observations 为136行详情观察和1行初始 visible_layout；没有后续双窗口120稳定基线。
- **03:02:51.522Z**：任务栏 UI tid25468 panic 为 `RefCell already borrowed`，位置 `examples/../src/desktop.rs:880`；同一时间戳最后一条普通日志为 `operation=taskbar_created result=observed`。该日志文字不证明有人主动重启 Explorer，也不单凭时间接近推断OS消息与panic的完整因果。
- **03:02:51.613Z**：同一PID/TID记录 `panic in a function that cannot unwind`，比前事件晚91ms。Windows Application Error 1000在 `03:02:52.2609176Z` 报告该验证EXE异常 `0xC0000409`；原进程handle退出码为 `-1073740791`。
- observer 的真实失败为 **`Existing taskbar monitor remained clipped or overlapped for more than 1 second`**，exit1。原stderr经hex检查（非UTF-8省略号字节 `A1 AD`）后按GBK解码核对。该几何门槛失败与上述panic分别保留，不猜哪个是首因。
- 详情被协调器关闭后，末次窗口观察 `visible=false`，随后以独立 visibility/PMv2 guard 原因exit1；`manual_end` 为 `passed=false`、`actual_120_to_144_observed=false`。不把该关闭后的guard当作任务栏panic首因。

本轮没有PNG、没有完整120→144通过，也没有完成03 / 11 / 13正式验收。当前已发现真实产品故障；独立 `fix03-dpi-reentrancy` 作者正在做回归与修复，另有离线dump证据分析。这里不提前宣称根因或修复已验证。

## 恢复与数据保护

用户确认回到150%。`state-after.json` 于 **03:03:54.0614486Z** 记录实际144 DPI；三个owned进程均不在，两个验证窗口HWND均0；原任务栏root65796、parent65854及buttons131386保持，buttons边界 **(74,1540)–(2157,1600)** 与 `state-before.json` 完全相等。Run值前后均不存在。

四份原版数据与native宿主历史文件的字节数/SHA256前后完全相同；合并者独立比较原JSON值确认。此处不收录用户目录路径。没有系统修复、重试或主动Explorer重启；用户可继续使用电脑，CPU不再采样，后续实际DPI须先修故障再新协调。

## 原始材料索引与哈希

runtime根：`E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-d066c5e5-20261023/`。`raw-file-hashes.json` SHA256 **`1AFB35FB30008E84D68DB673BE937AA0FD807CAEAD0A5DFD5D27562E21475A0B`**；合并者独立读取其全部 **25行**，逐项验证存在、字节数及SHA256，全部匹配。以下为关键指针；dump / event 只保留外部材料与哈希，不提交原dump、原event或用户路径。

| runtime相对文件 | 字节 | SHA256 |
| --- | --- | --- |
| ready.json | 957 | 8045D40E9FB268CECC2555A3CD57D30B8FF8CF6A0C93210290F4C253D7FC656E |
| coordinator-states.jsonl | 316 | 5D18487C6F101BD56AAD1DF11DE7CD5B790F672989B9123C0AF273BD1CCA0B9C |
| details/manual-dpi.jsonl | 118543 | A43E2D6154771EA037DF1D3787EB3FCF684339C7B19D2E6E8B0EF7EA505BC4FD |
| taskbar.json | 68819 | 73CBB8FEB9564D8DAFA590C8F8C7EB87C764FBD5610F9A06D5C7323F203BB9C4 |
| observer.stderr.log | 379 | 88EFD08F0D10DC73380B4475369881D32270EAAEEBC92D4402D00693BC743FBB |
| state-before.json | 1914 | F4C87F65D393544DF184D29040871480F922566908427A0EC8900F75C29FB54C |
| state-after.json | 2273 | 502ED62AED63372BEDAD8F6C06C0666B10775DB14BE5A322CD455D82DE6C8EEE |
| own-windows-crash-events.json | 1040 | 520AA810DAE1AB74BF3C7846BBAF058C42323754E3332AD58CA4EE414E793292 |
| taskbar-store/logs/crashes/desktop-1792810934391-2904-0-2904-000000/event.txt | 917 | 5CBA854024A94F93708511DFC48B50DB7C51F353BD934BC41DD504DAC91705F7 |
| taskbar-store/logs/crashes/desktop-1792810934391-2904-0-2904-000001/event.txt | 982 | 40A34516B99CB8AE1ED99A7CABE97C7B68195DFEB9A1CDCD2795CDBC48A679A0 |
| taskbar-store/logs/crashes/dumps/desktop-1792810934391-2904-0-2904-000000.dmp | 114256 | FD88D45F72FEDC3A58E6C342EDE8A9BECA5E2A4DED034CCAFAFF45F2E4494ED6 |
| taskbar-store/logs/crashes/dumps/desktop-1792810934391-2904-0-2904-000001.dmp | 125456 | CA6D746408533068BE61C7D4EBC2101417F246881014BEB5FABA711D56F3A4E9 |

两个dump均标记 `MiniDumpNormal` / `dump_context=process_snapshot_not_panic_stack`，不能冒称保存了panic触发点的精确异常栈。旧三次raw / 成功检查不覆盖改写；03 / 11 / 13保持in-progress，未完成验收框、所有Blocked by及resolved **23 / 48** 不变。本次仅证据文档，不开启新功能票。

## 独立离线报告补充（同日）

独立代理已使用既有本地CDB、冻结EXE及匹配私有PDB分析这两份dump，未启动目标、attach、下载符号或执行桌面操作。专属合并者只读取其既有报告与inventory、保存文件身份，没有重做dump分析。

- 报告：`E:/RIIR/TrafficMonitor-rs-notes/dpi-d066-crash-evidence.md`，11403字节，SHA256 **`8e4a8553009735ff7c414264271a6ea6bbd9f34fbcedf4b777918e92a133ffb5`**。
- 结构 / 哈希inventory：`E:/RIIR/TrafficMonitor-rs-notes/dpi-d066-artifact-inventory.json`，6745字节，SHA256 **`7b29c96b388da6048dd5c24ebda3e6253c3ecc687ed6beff38bed458813c7fde`**。两份结构记录均无type6（ExceptionStream）。
- 匹配PDB的第一份主线程保存栈支持：`WM_TIMER(0x113, TASKBAR_TIMER=2) → WindowState::reconcile_taskbar:889 → TaskbarDisplay::reconcile:515 → set_rect:628 → SetWindowPos → nested window_proc(本次注册TaskbarCreated=0xc0bd) → reconcile_taskbar:880 → 同一RefCell borrow_mut panic`。外层reconcile在SetWindowPos期间同步进入嵌套回调，是已捕获的重入链；`0xc0bd` 只属于本次注册值。
- 第一份snapshot中线程正在panic hook内等待dump worker，保存栈保留业务调用者，栈顶等待不等于业务故障点。第二份同线程保存了cannot-unwind及相同外层调用链，支持这是一条失败序列。
- 两份dump没有ExceptionStream。CDB `.exr -1` 的 `ExceptionAddress=0 / ExceptionCode=80000003` 不能解释为业务breakpoint或最终 `0xC0000409` 异常上下文；最终退出来自运行观察，不从该数值推断栈缓冲区越界。也不把release优化的不可用局部变量显示当成空指针 / 内存损坏证据。
- 已捕获的业务重入链不证明谁发送TaskbarCreated、Explorer是否重启或Windows内部缩放通知机制；系统DLL导出范围的近似符号名不能给系统内部函数赋予精确语义。修复与回归保证仍由独立 `fix03-dpi-reentrancy` 提供，尚未因此关闭03 / 11 / 13。
