# 登录与采集生命周期

桌面程序的托盘/任务栏菜单提供“登录与进程采集设置”。勾选项只有按“应用并保存”后生效。登录自启注册到当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `TrafficMonitor-rs` 字符串值，命令为带引号的完整 EXE 路径和 `--login-startup`。无需管理员授权；它与服务的系统启动配置各自独立。程序移动后需在新位置重新保存。登录启动隐藏主设置窗口，任务栏/托盘继续提供入口。

首次运行两项均关闭，避免尚未明确设置时注册启动项或请求权限采集。普通启动不改写注册表；用户明确保存登录设置或确认导入宿主 `auto_run` 后才写入或删除本应用的 Run 值，保留其他应用的值。ZIP 开发、测试和构建过程均不自动注册程序。

[Windows Run 文档](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)规定完整命令行不超过 260 个字符。本应用按 [Win32 Unicode 字符串](https://learn.microsoft.com/en-us/windows/win32/learnwin32/working-with-strings)的 UTF-16 代码单元计数，包含路径两侧引号及 ` --login-startup`；补充平面字符占两个代码单元。这里采用 [Windows 宽字符串长度](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/strlen-wcslen-mbslen-mbslen-l-mbstrlen-mbstrlen-l)的口径，不把 [REG_SZ 存储所需的末尾 NUL](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regsetvalueexw)算入命令文本，所以正好 260 个代码单元仍可保存。启用时超过限制会提示将程序移至更短路径，并保留原启动项和登录选择；确认宿主导入使用相同检查并记录该组失败。路径过长不妨碍明确关闭登录自启。

`%LOCALAPPDATA%/TrafficMonitor-rs/login-settings.json` 使用版本 1：

```json
{
  "version": 1,
  "login_startup_enabled": false,
  "process_monitoring_enabled": false
}
```

`process_monitoring_enabled` 是应用级采集选择，服务面板“请求采集”和“释放采集请求”也会保存它。进程详情或排行窗口的显示/关闭不拥有采集请求。启动时启用该选择只请求已安装服务的采集；缺少服务、服务停止或访问失败通过服务面板和日志显示，不自动安装、不申请 UAC。服务故障恢复由控制器负责；退出/注销终止控制器后不能恢复。

`login_startup_enabled` 表示希望的登录选择。界面和启动日志另外读取实际 Run 命令：只有与当前程序带引号的完整命令匹配才报告实际启用；缺失或路径不匹配显示“注册待应用”，关闭选择但仍有 Run 项显示“移除待应用”。外部禁用启动项、移动 EXE 或系统启动策略可能改变实际启动结果，仍需真实登录验证。读取损坏或更高版本的设置时关闭本次进程监控并报告原因，原文件保留，保存拒绝覆盖；设置保存失败时回滚本次 Run 变更。

宿主 `[general] auto_run` 导入到该选择，保留 `process_monitoring_enabled`；导入收据使用独立的 `login_baseline` 比较后续新版选择，默认重导入保留修改，明确覆盖才替换。原生确认导入通过与设置 Apply 相同的注册边界生效，并报告实际匹配状态；测试传入非启动键。旧收据在普通启动时可补存希望的选择，但不注册当前开发程序，并显示实际注册待应用。已有原生选择时补存路径保留该选择，后续重导入继续保护它。后续 20 号进程设置映射应写入上述 `process_monitoring_enabled`，遵循显式导入及较新本地设置保留规则，不得影响登录 Run 注册。

正常退出记录 `process_monitor/user_exit`，已提交的会话结束记录 `process_monitor/session_ending`，结果为 `stop_requested`。两者永久释放当前桌面控制器请求，并停止基础采样/历史。服务端管道失效也释放对应连接的请求；全部请求释放后停止采集，无请求时没有供用户历史累计的采样流。`WM_QUERYENDSESSION` 只同意结束，未提交或取消的会话结束不停止采集。这里的消息处理覆盖代码路径，不代表已执行真实注销。

## 人工验收（待执行）

本票自动验证只使用 `HKCU\Software\TrafficMonitor-rs\Tests\...` 非启动键及独立临时数据目录。真实用户 Run 值、服务安装和当前会话均未改变。以下步骤需要安排一次允许注销/登录的验证时段，并使用固定最终 EXE 位置及匹配构建符号。

1. 记录当前 `TrafficMonitor-rs` Run 值是否存在及其完整原值、当前 `login-settings.json` 原始内容、服务状态、主程序构建与用户历史文件大小/修改时间。保留备份以恢复验证前的选择；不要触碰原版 `TrafficMonitor` 的启动项。
2. 以普通权限打开固定位置的桌面程序。在“登录与进程采集设置”显式启用登录启动；无服务时先保持进程监控关闭。确认仅本应用 Run 值写入，未出现 UAC；主动退出后记录 `user_exit` 和正常退出日志。
3. 实际注销并重新登录。确认 EXE 自动运行、Windows 进程令牌未提升、任务栏/托盘入口和基础网速/CPU/内存可用、没有 UAC；读取日志中的 `login_launch=true`。未安装服务时确认进程监控缺失提示，基础功能继续工作。
4. 若本次已另行授权安装服务，显式安装/启动服务，再启用并保存进程监控。使用真实网络流量确认服务请求数为 1、采集有效；关闭进程详情/排行窗口后请求仍为 1。随后主动退出，确认管道请求归零、服务空闲，历史文件停止增长；至少观察两个采样间隔并保存日志与文件时间/大小证据。
5. 再次登录，确认保存的启用选择自动连接并采集。实际注销后从另一受控会话或机器级服务日志确认请求归零和服务空闲；无人登录期间历史停止增长。重新登录后记录新桌面运行及新采集会话，避免把计数器重置视为新增历史。
6. 单独测试意外断开：在已采集的受控桌面进程上安排异常终止或管道失效，确认服务释放请求且无用户历史继续写入，保留异常与正常退出的独立日志。不要以发送合成 `WM_ENDSESSION` 代替真实注销验收。
7. 按备份恢复验证前登录/采集选择及本应用 Run 值，记录实际结果。若服务操作已另行安排，按相应安装验证流程恢复服务状态。

没有完成上述实际登录、退出、注销、连接失效和历史停写检查前，15 号验收不能标为 resolved。
