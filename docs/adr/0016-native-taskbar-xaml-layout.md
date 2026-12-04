# 用独立 Rust DLL 预约原生任务栏布局

原生 Windows 11 的内容桥同时承载任务按钮与任务栏背景，缩移整个桥会让透明监控露出桌面；外部兼容 HWND 和 UIA Resize 也未在当前系统上提供真正的按钮空间预约。用户于 2026-12-04 接受先隔离验证、再在当前 Explorer 验证的 Rust XAML 布局适配 DLL：只给已核对宿主身份的任务按钮容器增加左边距，由系统收缩任务按钮，保持背景和通知区完整。

在 ADR 0011 的依赖方向外增加 `desktop → taskbar-layout`，后者不依赖 core、服务、Reactor 或应用界面；ADR 0007 的两个产品进程与界面归属继续保留，Explorer 中只新增这段布局适配代码。使用 `windows` 0.101，并用同版本 `windows-bindgen` 生成其尚未预生成的少量 SDK diagnostics 接口；恢复布局后取消订阅，桌面进程退出也触发恢复，DLL 的代码固定驻留到 Explorer 退出，避免仍被 COM 或窗口过程引用时卸载。
