# 精简默认 ZIP

Status: ready-for-human
Progress: resolved

用户要求精简 DLL/MUI 过多的自包含包。默认构建和打包改用已安装的 x64 Windows App Runtime 2（最低 2.6.4），当前默认 ZIP 包含两份 EXE、`traffic_monitor_taskbar_layout.dll`、皮肤、README 和 PACKAGE.json，不附带私有 App Runtime。保留显式 self-contained feature / 打包开关；匹配 EXE/PDB 符号归档继续保存在包外，收据记录其路径与身份。

验证默认系统框架启动和可选自包含启动、正式包清洁解压/哈希、包外符号匹配、精简目录内没有私有运行时及调试文件。不修改 UI、用户设置、服务注册或系统网络。

已实现：setup 变为可选构建依赖，仅在 self-contained feature 下暂存；默认打包不复制运行时及 PDB，匹配符号仍经原有 GUID/age 检查后在外部归档。默认模式 5 项 WinUI 测试通过，可选自包含模式的原生生命周期测试通过；PowerShell 语法及格式检查通过。默认精简包与自包含包均已验证，正式收据见 [evidence.md](../evidence.md)。
