# 原生主监控文字共用 GPU 画布

Status: resolved
Type: task

将原生主监控窗口中的内存、网络、CPU、采样间隔、运行说明和构建信息 STATIC
文字迁至 DirectWrite/DirectComposition。复用现有 windows crate 和状态文字
renderer，不增加依赖。多个标签共用父 HWND 的 below-children 合成表面，保留
标准 STATIC 的直接父子关系、控件 ID、文本、字体消息和可访问名称。

原生连接 COMBOBOX、可复制的接口说明 EDIT、设置页和按钮保留系统绘制。父窗口
继续使用系统重定向并裁剪子控件。隐藏标签不参与场景；所有标签隐藏时不初始化
GPU，并移除先前帧。字体、实际矩形、DPI、系统颜色和文本均在原生调用前冻结。
窗口销毁前解除合成绑定，避免为每个文字标签创建独立图形设备。

验证硬件/WARP、多个标签的实际字形及裁剪、文字缩短、显示/隐藏、尺寸和 DPI、
父/子销毁顺序、文本/字体和 ID 行为。复用原生桌面退出、设置、语言、字体与
刷新回归。不启动真实产品，不操作用户数据、服务、网络或 UAC；沿用固定 E:
target、Cargo 默认增量和动态 CRT。

## 实现与验证

`native_status::StatusCanvas` 复用既有状态 renderer，以同一个 below-children
Surface 绘制六处标签。标准 STATIC owner 通过 Weak 引用通知画布失效，每个标签
自己的 GPU renderer 保持未初始化。场景保存实际 HWND 矩形、复制的 LOGFONT、
文本、DPI 和系统颜色；文字及矩形各自裁剪，非标签区域为透明。相同场景且设备
有效时保留旧帧，设备解绑后即使场景相同也重建。全部标签隐藏时解绑整个画布。

直接父子关系、控件 ID、文本/字体消息保留。标签通过 native_ui_dpi 的创建适配
保存原有 DIP 布局基准，父窗口保留重定向并设置 WS_CLIPCHILDREN。原生接口说明
EDIT 继续支持选择/复制，连接 COMBOBOX、设置页和按钮保留系统绘制。父窗口和
画布 owner 的两种销毁顺序均由测试覆盖。

151 项不重复回归通过：桌面库 99 项，桌面退出/原生对话框/语言/硬件设置/浮窗/
详情状态/DPI/连接/共享主题集成共 52 项；1 项 WinUI 私有桌面 fixture 沿用原来的
ignored 标记。最后定向复核新增画布及上一阶段状态 renderer 的 7 项测试，以及
真实完整 controller 的控件 ID、直接父子关系、字体、窗口样式和只读 EDIT 边界。
GPU 使用硬件/WARP，快照注入 96/120/144/168/192 DPI，不更改系统缩放。

扩大回归发现旧 desktop_exit fixture 仍通过 HDC 读取已迁移的顶部状态，以及通过
GetLayeredWindowAttributes 读取已改用合成透明度的普通浮窗。前者改为读取仍由
GDI 绘制的操作反馈 EDIT，保留变化/不变刷新时的真实已有像素与消息计数断言；
顶部状态的实际字形由 GPU 读回覆盖。后者对照既有 floating_window 测试，核验
当前非 layered 窗口策略和每次真实菜单命令后的持久化透明度，不再调用退役的
layered 读取契约作为正常模式透明度判断。完整浮窗和 controller 回归均通过。

Clippy 完成，新画布、renderer 和新增生产代码没有告警；既有告警保留。全 workspace
所有目标编译通过。没有增加依赖、静态 CRT 参数或 Cargo 增量配置。

日志和后续冻结包根目录：`E:/RIIR/TrafficMonitor-rs-notes/metric-canvas-20261202/`。

## Answer

已在 codex/directwrite-metric-canvas 完成，冻结实现提交为
05633fc2bbb667d0ee90be15f2c85f4b0b81fd7e。两个产品共用 core Build ID
0.1.0-05633fc2bbb6-1796230998595。

正式包为 `package-05633fc/TrafficMonitor-rs-0.1.0-05633fc2bbb6-1796230998595-windows-x64.zip`。
双产品 Cargo JSON 中的 core Build ID、EXE/PDB GUID+age、外置符号哈希、ZIP
清单及解压后的 52 个文件全部核验通过。两个 EXE 继续直接导入动态
VCRUNTIME140.dll，没有 gdiplus.dll 直接导入或静态 CRT 参数。

桌面 EXE 12,764,672 B，服务 EXE 1,616,384 B，ZIP 5,888,758 B。
ZIP SHA256：DC44D010839DA5503B33CA5ED385E16D6ADF78075921AB2F65738C95AB3F911E。
回执为 `package-05633fc/receipt.json`，汇总为 `verification-summary.json`，
计数和源码审计为 `source-audit.json`，复核脚本为 `verify_package.py`，位于上述
notes 目录。

未启动真实产品做人工观察，未修改日常用户数据、系统服务或网络。
其他原生标签/只读 EDIT 的缓冲绘制、列表/按钮、字体/背景/区域兼容 API 仍保留。
收尾提交仅更新记录，不改变冻结包中的产品代码。
