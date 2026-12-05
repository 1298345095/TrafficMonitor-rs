# 05：基础显示设置与保存验证

2026-10-15，独立分支 `codex/ticket-05-settings`，起点 `ee4663b`；已合并任务 03、07、17 与集成分支截至 `07bb94b` 的内容。批准的公开测试边界为设置读写/校验、显示内容与任务栏显示；无需重复申请 seam 批准。

## 实现

- 原生主界面右侧提供四个有序槽位，每槽可选择上传、下载、CPU、内存或不显示；拒绝空列表与重复项。
- 网速提供自动字节、KiB/s、MiB/s、自动比特，分别明确二进制字节与十进制比特换算；内存提供使用率、MiB 已用/总量、GiB 已用/总量。
- 刷新间隔为 250–3000 毫秒整数。应用后修改实际 `MonitorWorker` 的 `recv_timeout` 周期，UI 250 毫秒轮询与任务栏恢复周期保持独立。任务 17 的精确流量差值仍在采样 worker 内、发布快照前累计。
- `DisplaySettings` 是校验、持久化与任务栏内容的共同模型。`TaskbarDisplay` 接收拥有内容的 `DisplayContent`，在原生 GDI 层测量实际文本和稳定宽度提示，以最多两行、按列排列的布局显示。任务 03 的 reconcile 从完整基线计算一次预留空间，保留最新内容以供窗口恢复。
- 独立文件为 `%LOCALAPPDATA%/TrafficMonitor-rs/display-settings.json`，JSON schema version 1；完整临时文件写入、同步并关闭后才替换目标。读取失败保留原文件并明确说明当前使用默认值。保存失败保留当前生效设置，显示可复制、自动换行的目标路径及 OS 原因，结构化事件保留 Windows 错误码。
- 诊断、更新与历史各自的既有文件和入口继续保留。本票不保存任务 04 的临时网卡选择，不把可能重用的数值接口索引当作重启身份；本票的重启恢复范围是上述监控项、顺序、单位和间隔。

## 自动检查与 TDD

设置公开接口先 red 后 green：[首次缺失设置接口](05-settings-red.log)、[失败保存不得删除既有临时文件的行为回归](05-save-ownership-red.log)。任务栏内容输入及布局回归先 red：[DisplayContent 输入尚未实现](05-layout-red.log)，随后全部任务栏原生 fixture 通过。

最终 [检查](05-check.log)、[全部测试](05-tests.log)、[严格 Clippy](05-clippy.log) 通过。共 51 passed，1 ignored；ignored 项为仅由崩溃测试在独立子进程启动的 `crash_probe`，其父测试均通过。12 个任务栏 fixture 包括内容改变后的宽度、子窗口被销毁后的最新设置恢复、一次性预留和退出还原。

所有 Cargo 命令仅对本次调用指定 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-05`，未修改全局配置。Context7 查询 windows-rs 原生控件未返回对应资料，因此查阅本机固定 `windows 0.62.2` 源码中的 `CreateWindowExW`、`GetWindowTextW`、combo 消息与 GDI 边界。

## 实机结果

最终 [原生联合报告](05-native-settings.json)，对应 EXE SHA-256 `D1FC2DB111772346223E302A9FC68B2AD1D0936133EDE038897E3C821E801935`，构建 ID `0.1.0-db75f77d3d3a-1792058452051`。普通权限 PID 3484、47396 均正常退出；见 [首次运行日志](05-first-run.log) 与 [恢复运行日志](05-restored-run.log)。

| 场景 | 观察结果 |
| --- | --- |
| 内存 → 下载，GiB / 自动比特，750 ms | 任务栏实际可见两行，193 物理像素宽；实际采样间隔 0.76 秒 |
| 输入 42 ms 或重复内存项 | 显示明确校验原因，保存文件和当前设置未改变 |
| 创建仅本进程的临时文件冲突后保存 | 显示“未应用、未保存”、完整文件路径和 `os error 80`；日志 `save_display result=failed windows_error=80`；旧设置继续采样 |
| CPU 单项，500 ms | 任务栏立即缩为 121 物理像素，实际间隔 0.51 秒 |
| 主动退出并重启 | CPU 单项、两个单位选择、500 ms 与全部槽位恢复 |
| 500 ms 时打开任务 17 历史，再隐藏 | 原生历史显示 1 个真实日期行、正常保存状态；主界面响应且采样继续 |

已人工检查 [选择界面](05-settings-selected.png)、[可复制且完整换行的保存失败原因](05-settings-save-failed.png) 与 [实际任务栏文字](05-taskbar-selected.png)。重启恢复由原生槽位/单位 combo 的 `CB_GETCURSEL`、刷新输入与状态 `WM_GETTEXT`、嵌入任务栏文字和实际间隔读回确认；打开历史后隐藏窗口的额外主界面截图为空白，未纳入视觉证据。脚本的任务栏截图使用线程级物理坐标上下文，恢复原上下文，并检查可见文字像素。首次截图暴露的长路径裁切与虚拟坐标问题已经修复，没有将空白截图当作可见性通过证据。

烟测开始时没有本票的配置文件，结束时已删除仅烟测创建的文件，报告 `original_config_existed=false, original_config_restored=true`。脚本对已有配置采用原始字节备份/恢复并核验一致性。未重启 Explorer、修改系统 DPI/网络、安装服务、下载外部测试文件或操作原版程序；仅启动/关闭本次测试自己的进程。

匹配的 EXE/PDB 已通过 CodeView GUID/age 核验，清单见 [05 符号清单](05-desktop-symbols.json)，实际文件保存在 `E:/RIIR/TrafficMonitor-rs-notes/symbols-05/0.1.0-db75f77d3d3a-1792058452051/desktop`。

本票六项验收均有上述支持。实际 Explorer 重启、系统 DPI 变化、休眠和长期稳定性仍分别按对应票验收；本票没有将 fixture 或本次设置烟测替代那些检查。

## 独立审查与集成验证

2026-10-15，对固定候选 `2ac5bf3bd82633d48c5d736fb30b1003d0080a1c` 相对 `07bb94b` 的变更进行了 Standards / Spec 两轴独立只读审查，两轴均无可报告问题。另核对任务栏测量与绘制共用有序内容、最新设置在 child-only 恢复时仍保留、预留空间由完整基线计算一次、原生回调的 `Cell` / `RefCell` 借用范围，以及采样 worker 的历史累计和错误通道，未发现阻断项。

集成基线为 `18997ed2015a73c357b541de94913f4c6975de62`，已含任务 30 及其动态链路速率变化不丢弃公网 IP 结果的修复。合并仅在 `desktop.rs` 的导入与 `main.rs` 的模块声明发生冲突，均保留两边内容；任务 30 的窗口、40600 命令和监控刷新接线保留，任务 05 使用独立的 1500–1507 控件与 40400 命令。

合并后 [格式](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/05-integration-fmt.log)、[全部目标编译](05-integration-check.log)、[全部目标测试](05-integration-tests.log) 和 [严格 Clippy](05-integration-clippy.log) 均通过：56 passed、1 ignored（既有 `crash_probe`），包括 12 个隔离桌面任务栏 fixture。检查仅对当前命令设置 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`。本次集成没有启动真实桌面程序或新增实机验收；上方原生设置证据仍对应候选构建，Explorer / DPI / 服务等专项结果由相应票据单独记录。
