# 迁移详情状态文字的测量与绘制

Status: resolved
Type: task

继续渐进迁移。详情顶部 STATIC 状态的唯一生产 DrawTextW/DT_CALCRECT 路径需要
与显示一起迁移，避免 DirectWrite 测量和原生 GDI 换行规则不一致。复用 windows
DirectWrite/DirectComposition，保留原生 STATIC HWND 的文本、字体和可访问名称
语义，由有类型的 owner 持有子类状态与 GPU 资源；原生只读 EDIT 的选择/复制、
列表、按钮、字体句柄和区域 API 保留。

测量和呈现使用同一 DirectWrite 字体及换行布局。LOGFONT/HFONT 仅作原生字体
兼容元数据，保留准确的字重、样式、DPI 与系统消息字体。颜色从详情窗口同一主题
源同步，隐藏状态不冷启动 GPU，窗口销毁前解除绑定并移除子类/property。

验证硬件/WARP 字形像素、长中英文换行、窄宽度/DPI、字体和主题变化及原生 HWND
生命周期；复用详情的最小尺寸、连接面板、主题、刷新和 DPI 私有桌面回归。
保留剩余原生编辑框/按钮的实际 GDI 像素保留断言；GPU 文字不再以 HDC 截图验证。
不启用服务/UAC、不启动真实产品，不修改用户目录。沿用固定 E: target、Cargo
默认配置和动态 CRT。

## 实现与验证

`native_status::StatusLabel` 持有标准 STATIC、稳定 Box 状态和 GPU renderer。
WM_SETTEXT 仍由标准控件保存文本，暂禁原生即时绘制；WM_SETFONT 保留借用字体。
测量读取同一文本/LOGFONT/DPI 并交给 DirectWrite，WM_PAINT 提交合成表面。
正 LOGFONT cell height 通过 IDWriteGdiInterop 字体元数据换算为 em，保留字重、
斜体、下划线和删除线。该控件用 property 跳过原 GDI buffered-paint 子类。
主题来自详情窗口；隐藏测量不初始化 GPU，显示前 prepare 首帧。WM_NCDESTROY
移除子类/property 并解绑表面，支持子 owner 或父窗口先销毁两种路径。

GPU 快照注入 96、120、144、168、192 DPI，中英文长段落在硬件/WARP 上验证
换行与字形完整性；未改变系统显示缩放。
初始测试发现默认基线 pixel snapping 会受临时合成 atlas 位置影响，在非整数
缩放下引起一物理像素变化；状态 renderer 使用 NO_SNAP 保留局部小数基线。
调整后，同尺寸连续重绘和不同高度表面的可见字形逐字节一致，无需放宽像素断言。
另覆盖文本缩短/清空、主题/字体变化、detach 后重建、原生消息和隐藏资源生命周期。

106 项不重复回归通过：桌面库 96 项、详情/刷新/DPI/状态/连接/共享主题集成 10 项。
最后再运行状态模块 4 项，确认 CRLF 段落、表面尺寸及原生消息/销毁路径。
详情状态换行测试改用生产 DirectWrite 测量，并保留实际 HWND 几何、宽窄重排、
字体句柄和后续控件间距断言。共享主题的 GDI 像素测试改测仍用原生绘制的只读
action EDIT；父窗口重绘后直接比较已有像素，没有重新绘制子控件掩盖残留。
连接按钮旧像素残留测试继续通过。

日志及正式包根目录：`E:/RIIR/TrafficMonitor-rs-notes/directwrite-status-20261202/`。

## Answer

已在 codex/directwrite-status-label 完成，冻结实现提交为
dd41618ff126f2b8495f62681683e0652ac2ab4f。全 workspace 所有目标编译通过，
Clippy 完成，新状态适配与改动的生产代码没有告警，其他模块的既有告警保留。
两个产品共用 core 提供的 Build ID 0.1.0-dd41618ff126-1796226908800。

正式包为 `package-dd41618/TrafficMonitor-rs-0.1.0-dd41618ff126-1796226908800-windows-x64.zip`。
EXE/PDB GUID+age、外置符号哈希、ZIP 及解压后的 52 个文件、两份 Cargo JSON
中的 core Build ID 均核验通过。两个 EXE 均直接导入动态 VCRUNTIME140.dll，
不直接导入 gdiplus.dll；没有静态 CRT 参数或新增依赖。

桌面 EXE 12,709,376 B、服务 EXE 1,616,384 B、ZIP 5,878,321 B。
ZIP SHA256：A1F9F6A54F989FBD57529C94ADEB831F73E9F06AF15327E4751970B42BE49532。
回执为 `package-dd41618/receipt.json`，汇总为 `verification-summary.json`，
源代码和测试计数检查为 `source-audit.json`，均位于上述 notes 根目录。

手写生产代码中已无 DrawTextW/GetTextExtentPoint32W/SetDIBitsToDevice/GdiPlus
引用。原生 STATIC/只读 EDIT 的缓冲绘制、系统按钮/列表、字体元数据、父窗口背景
和输入区域兼容 API 仍保留，不能据此声称 GDI 已全部移除。
本轮没有启动真实产品做人工观察，未修改用户目录或系统服务/网络。
收尾提交仅更新记录，不改变冻结包中的产品代码。
