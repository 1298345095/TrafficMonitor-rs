# 程序文件与普通窗口图标

Status: ready-for-human
Progress: packaged

用户报告程序没有图标，并询问是否已有静默启动。本票补齐图标，核实并说明现有启动功能，不更改登录注册与启动策略。

## 实现

- 复用仓库中已有的原版 `assets/tray/3.ico`，其来源、原始哈希和许可证已记录在 `assets/tray/README.md` 与同目录 LICENSE；包含 16、20、24、28、32、48、64、128、256 px 九幅原图。
- 新增 `app.rc` 的图标组资源，并通过精确固定的构建依赖 `embed-resource =3.0.12` 编译。该 crate 为 MIT、MSRV 1.76，适配本项目 Rust 1.95 和 MSVC；现有运行时依赖不具备 RC 构建能力。使用其现成编译器发现／链接能力，不另写资源编译基础设施。
- 图标资源链接到 Windows 二进制及原生测试，保留现有 manifest 链接方式；缺少资源编译器或资源编译失败会终止构建。图标全部位于 EXE 内，无需外置 ICO、DLL 或 MUI。
- 原生桌面窗口类采用嵌入图标；WinUI 设置与普通功能窗口通过薄 Win32 适配设置大小两种图标。Reactor 0.101.0 的公开图标属性接收文件路径，本票使用已嵌入资源，保留 HWND 策略在薄适配中。
- 每个普通窗口拥有其两个 DPI 尺寸的 HICON，DPI 改变时替换，并在 NCDESTROY 转发完成后释放。不对不同尺寸使用 LR_SHARED，避免缓存的第一个尺寸被复用；原生窗口类的默认图标继续采用模块共享资源。

## 静默启动核查

已有 `TrafficMonitor-rs.exe --login-startup` 路径，隐藏设置主窗口，悬浮窗、任务栏、托盘按原设置运行。没有任何可用入口时仍显示设置窗口。该参数本身不修改 Run 注册项；实际登录自启注册命令已经包含这个参数。致命启动错误仍报告，不把该功能解释为禁止所有错误提示。

文档已在 `docs/login-lifecycle.md` 补充手动用法，本票未增加 `--silent` 别名或新的设置选项。

## 验证

- 库／桌面编译检查通过。
- 格式、差异空白检查、库／桌面 Clippy 通过，沿用既有四项 lint 排除。
- 显式启用的私有桌面 WinUI 夹具以 `TM_WINUI_FEATURE=ranking` 运行通过：设置和排行窗口的大小图标均为有效 HICON，像素尺寸符合窗口 DPI；同一夹具内的隐藏原生窗口用合成 WM_DPICHANGED 验证 144／288 DPI 两种大小，并核对销毁后句柄失效。此为尺寸／生命周期自动验证，不冒称实际跨显示器人工验收。
- 首次夹具链接校验发现新增 GetWindowSubclass 在系统默认 comctl32 中没有命名导出，启动返回 STATUS_ENTRYPOINT_NOT_FOUND；导入／导出对照确认原因后移除多余的防重复安装查询，沿用窗口创建时只安装一次的策略。最终夹具已实际运行通过，没有为此新增系统控件库加载要求。
- 旧 `2a476cd` 正式包通过只读 PE 检查明确失败：图标组资源缺失。新测试 EXE 的九个图像资源逐字节匹配原 ICO，Windows Shell 可提取大小图标各一份；验证仅以数据文件方式映射 EXE，不执行程序。
- 测试构建保留既有 `disable_process_lookups_for_test` 未使用警告；产品 Clippy 无新增警告。正式包内两份 EXE 的九幅图标资源均逐字节匹配原 ICO，Shell 均可提取大小图标；桌面 manifest 的 asInvoker 与 Windows 兼容声明保留。

## Comments

- 构建依赖与 API 参考：<https://github.com/nabijaczleweli/rust-embed-resource>；使用 Context7 核对 `compile_for_everything` 与版本／MSRV／许可证。
- 日志：`E:/RIIR/TrafficMonitor-rs-notes/app-icon-{check,clippy,winui}-20261201.log`。
- 旧包 RED 与新测试 EXE 资源核验日志：`E:/RIIR/TrafficMonitor-rs-notes/app-icon-{old-package,debug-resources}-20261201.log`。只读验证脚本为外部 notes 的 `verify-app-icon-20261201.py`。
- 不修改真实用户数据、启动项、服务、网络或 Explorer；原生界面检查只使用夹具的非输入私有桌面。

## 交付

- 源码：`77371613ea16c911eb2a61ce1f266c47b3eed7ab`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/app-icon-package-20261201/TrafficMonitor-rs-0.1.0-77371613ea16-1796153201373-windows-x64.zip`，6,087,120 字节。
- SHA256：`72488F52304F81087D11B423161A63D5603C3805DCCBE694A8CB43A4912AD481`。
- 52 个文件干净解压及逐文件哈希核验通过，framework-dependent 分发保持不变，没有外置 ICO／DLL／MUI。最终图标只读核验日志位于输出目录 `icon-resource-verification.log`；核验未启动真实桌面产品或服务。
