# 其余功能窗口迁移验证

本轮把 17 个独立功能窗口及运行诊断窗口迁到 Reactor 0.101.0 / WinUI 3，仍使用默认 framework-dependent 精简分发。现有 Win32 兼容窗口代码保留作故障回退及原有领域/原生夹具使用；正常设置、托盘、快捷操作和任务栏入口转到新的命名窗口。任务栏嵌入、皮肤悬浮窗及系统文件属性仍由各自原生所有者处理。

## 实现边界

- `modern_dialogs.rs` 管理命名窗口及统一框架，分模块实现网络详情、宿主历史、服务、皮肤/任务栏外观、登录/快捷操作/语言/通知/排行选项、Top 5/进程详情、地理数据库、三类导入、帮助及诊断。
- `desktop_modern.rs` 接收领域候选，沿用已有 store、登录事务、采集所有者、历史 worker、地理更新器。设置草稿不通过隐藏 HWND 读写。主设置与功能窗口都在同一 WinUI STA 上，跨线程只有普通 Rust 值及线程安全句柄。
- 进程视图消费控制器已经接受的 retained activity 和排行快照，不重复累计；虚拟列表以完整进程身份为键，保留分组、连接、历史范围、签名与带冻结目标的操作确认。HICON 经本地 GDI+/IStream 薄适配复制为 PNG 字节；GUI 保留固定身份的编码图，避免工作缓存淘汰造成图标闪回。
- 导入先异步准备并冻结快照，再确认提交。取消预览不提交；确认后的进程导入 worker 交给桌面所有者，关闭窗口不会丢弃该任务。用户退出会等待已确认导入结束后关闭历史入队通道，采集请求先释放。
- 静态表单仅在等待响应时轮询；实时信息继续轮询。任务栏外观保留字体、颜色对、11 个标签、布局、图表、单位、4 个预设及主题策略；颜色选择在所选字段旁展开。

## 自动验证

- 默认构建 `cargo check --bin TrafficMonitor-rs` 通过。生产 bin 的严格 Clippy 通过；命令沿用旧代码既有的 4 项样式豁免 `collapsible_if`、`chunks_exact_to_as_chunks`、`manual_is_multiple_of`、`manual_midpoint`，未写入 Cargo 或 lint 配置。
- 13 个目标的回归合计 108 通过、1 个原生 WinUI 夹具默认忽略。覆盖进程详情/排行/操作、进程导入、历史浏览/导入、宿主设置导入、外观与外观导入、本地地理查询/更新、本地化，以及新增 PNG 复制和冻结进程确认测试。
- 原生 WinUI 夹具单独显式运行在不切换到前台的私有桌面上，使用独立临时目录、合成进程快照及 UIA。验证 18 窗口打开、去重、关闭重开、统一退出，真实表单编辑/保存读回，分组与连接显示，三类预览/取消，以及预览后源文件改变仍提交冻结历史快照。没有安装服务、触发 UAC、更改系统网络/TUN 或注册登录启动项。
- 中英文整体验证均通过；长页以分页滚动到达底部，等待合成动画结束后截图。英文 ToggleSwitch 的开/关文字显式使用应用词典。主设置原有的排序、跨页编辑、保存、隐藏重开及关闭检查继续通过。
- 补齐历史流量的七列月历，沿用领域层的每月日期和周首日，逐日显示上传/下载；缺失日期显示“无记录”，方向未知时保留合计。英文星期及日期选择提示由应用词典提供，日历模式禁用不适用的结束日期、分组和全部日期控件。
- 最小宽度英文整体验证通过（180.22 秒）：普通窗口 720 DIP、进程详情 1000 DIP；长页滚动、独立进程选择区和固定页脚均检查到达。窄窗进程累计列标题改为换行。最后的日历定向验证通过（36.90 秒），UIA 实际切换日历并核对 1 MiB 上传及“无记录”。
- 最后进程详情定向验证通过（39.27 秒）；最终生产 bin Clippy、格式和差异检查通过，受影响的历史浏览及本地化 14 项回归通过。日志分别为 `dialog-final-details-20261201.log`、`dialog-final-history-20261201.log`、`dialog-final-clippy-20261201.log`、`dialog-final-regression-20261201.log`。
- 最终英文窄窗图片由图片子代理复核通过：日期提示为 “Select a date”，进程速率及累计列表头换行完整、与数据不重叠；日历底图可见 6–31 日七列及 “No records”，月初记录由 UIA 文本断言覆盖，未声称该截图覆盖月初单元格。

## 退出崩溃复现与修复

原始测试在多个子窗口仍打开时退出，得到 `0xc0000005`；cdb 位于 `D:/Windows Kits/10/Debuggers/x64/cdb.exe`，捕获到 WinUI 2.7 的 input/composition 清理调用栈，附近有 `RPC_E_WRONG_THREAD`。对照先逐窗关闭再退出通过。

程序现先从 Application 声明移除子窗口，等待组件释放回执，然后调用全局 Exit。原始“子窗口仍打开时退出”路径已通过回归；没有用忽略异常或泄漏线程替代关闭。

证据保留在 `E:/RIIR/TrafficMonitor-rs-notes/dialog-debug-20261201/`：`cdb.log`、`exit.dmp`、`local-stack.log`、`close-features-exit.log`、`ordered-exit.log`。分页夹具曾发现一次滚动请求在私有桌面停在中间位置；最终验证逐页推进并检查进度及稳定底部，没有据此宣称普通用户桌面上的滚动已做人工验收。

## 外部材料

- 日志：`dialog-migration-check-20261201.log`、`dialog-clippy-20261201.log`、`dialog-regression-20261201.log`、`dialog-lifecycle-en-20261201.log`、`dialog-lifecycle-zh-20261201.log`，均位于 `E:/RIIR/TrafficMonitor-rs-notes/`。
- 图片：`E:/RIIR/TrafficMonitor-rs-notes/dialog-captures-20261201/`，图片由用户授权的图片子代理检查。英文进程操作按钮已改为纵排，固定底部按钮和分页底图均另行检查。
- 缓存继续使用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`，串行编译。没有设置 `CARGO_INCREMENTAL` 或增量 profile 字段，沿用 Cargo 默认配置。
- 当前机器已装 Windows App Runtime 2.7；本轮不构成未安装该全局框架的其他机器验收，也未在用户数据根下启动正式产品。

## 最终精简包

- 源码：`18b67e04e78263faa8be3c3725ba686d06328bd0`（干净提交）；初始迁移提交 `4151621eb727a1adf46b2ca85987d9b48acbf5a5`。
- [下载 ZIP](E:/RIIR/TrafficMonitor-rs-notes/feature-windows-final-20261201/TrafficMonitor-rs-0.1.0-18b67e04e782-1796121765628-windows-x64.zip)，约 5.2 MiB。内容仅为桌面/服务两个 EXE、README 和 PACKAGE.json；不含 DLL/MUI/PDB，依赖已安装的 x64 Windows App Runtime 2（最低 2.6.4）。
- SHA256：`0989F80EFDFA80B1A66BBC6ECA0FDD15A578254C84C2E735E8B9ADB87980279A`。
- [打包收据](E:/RIIR/TrafficMonitor-rs-notes/feature-windows-final-20261201/receipt.json)记录两个 EXE 及包外 PDB 清单、GUID 与哈希；独立脚本逐一核验通过。
- [独立验证收据](E:/RIIR/TrafficMonitor-rs-notes/feature-windows-final-20261201/isolated-verification.json)：仅复制最终源码的冻结测试 EXE 至新目录，18 窗口打开/去重/关闭重开/统一退出及保存读回通过（57.73 秒）；实际 XAML 从系统 `Microsoft.WindowsAppRuntime.2_2.7.0.0_x64__8wekyb3d8bbwe` 加载。仅复制服务 EXE 至另一新目录后无参数运行，按预期输出用法并返回 1，没有进入 SCM 操作。
- 冻结测试构建日志为 `dialog-frozen-test-build-20261201.jsonl`；最终打包和独立验证日志分别为 `dialog-final-package-20261201.log`、`dialog-final-isolated-20261201.log`，均在 notes 目录。先前 `4151621` 包已被此包替代。
