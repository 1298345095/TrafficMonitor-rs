# 将任务栏原生外观预览迁入 GPU 子窗口

Status: resolved
Type: task

继续用户授权的渐进迁移，删除原任务栏外观预览中的 WIC 整帧渲染/CopyPixels/
SetDIBitsToDevice 提交与 HDC API，复用既有 DirectWrite 布局、taskbar::paint
及 DirectComposition Surface。windows crate 已满足 HWND/DirectComposition 需求，
不新增依赖。

预览独占无 GDI 控件的子 HWND，父设置窗口继续保留系统重定向及原生控件。保留
原预览位置、RGB 背景展示、字体/预设/图表、草稿与保存语义、DPI 和关闭重开行为。
显示前准备首帧；HWND 销毁前解绑合成资源；隐藏的回退页面不初始化 GPU。

将原 HDC 位图测试迁至 GPU 纹理读回，保留其行为断言，增加硬件/WARP、纹理重建
与私有非输入桌面的子窗口几何/更新/生命周期验证。复用固定 E: target，沿用
Cargo 默认增量与动态 CRT，不启动真实产品、安装服务或操作用户设置。

## 实现与测试

`taskbar::AppearancePreview` 独占非交互 GPU 子窗口及其状态。字体按 TaskbarFont
复用；DPI、预设、数字、图表变化均使用真实任务栏的 paint::measure_layout/draw。
预览背景仍按原 RGB 显示，不将透明预设变成透明设置页面。正文不再使用 HDC、
WIC bitmap target、CopyPixels 或 SetDIBitsToDevice，也不产生整帧 CPU 色彩图。

原外观窗口仅传递冻结的 DisplayContent/GraphHistory，并按既有 DIP 位置摆放
子窗口。Rc 保留子窗口 owner 后再释放 RefCell 借用，随后才调用原生布局/绘制。
父窗口使用 WS_CLIPCHILDREN 保留原生控件表面；子窗口使用
WS_EX_NOREDIRECTIONBITMAP，显示前准备首帧，在 WM_NCDESTROY 中解绑资源。
隐藏页面的 update 和 WM_PAINT 均不会冷启动 GPU；显式 prepare_frame 用于显示前
提交。关闭重开保持同一子窗口 owner，不修改采样、草稿、持久化或预设应用语义。

109 项不重复测试通过：桌面库 90 项，再补隐藏子窗口资源/销毁与跨 DPI 上下文两项回归；
外观模型 9 项、导入 7 项、原生编辑器 1 项。原 taskbar_appearance_native 的
7 项 HDC 位图测试迁入桌面库的 taskbar::preview::tests，行为断言保留并改为实际
GPU 纹理读回；新增字体修改/设备重建、隐藏页面/生命周期与跨 DPI 调用测试，
共 10 项预览测试。主动布局与呈现均匹配子 HWND 的 DPI awareness，返回后恢复
调用线程原有上下文。设备重建由主动 detach 后重新提交触发，并未重置显卡驱动。
硬件和 WARP 验证覆盖灰度抗锯齿、背景、文字/速率分栏、图表缺失值和场景重建。

私有非输入桌面的编辑器验证预览类、DPI 后的实际物理矩形、非交互标志、首帧提交、
字体/预设更新、未保存草稿不发布设置、保存失败保留/重试、隐藏期间延迟呈现和
关闭重开/销毁。没有启动真实产品做人工观察。

全 workspace 所有目标编译通过。Clippy 命令完成，新增预览适配和编辑器改动没有
告警，taskbar.rs 和其他模块的既有告警保留；未新增 lint 抑制或外部依赖。

日志及后续正式包目录：`E:/RIIR/TrafficMonitor-rs-notes/appearance-preview-20261202/`。

## Answer

已在 codex/direct2d-appearance-preview 完成，最终冻结提交为
b403de38e3f71a21b57fb5f3ec3ed3aaf195bf9b。两个产品使用同一 core 提供的 Build ID
0.1.0-b403de38e3f7-1796224844685。EXE/PDB GUID+age、外置符号和解压后 52 个
文件的清单与哈希核验通过，保留动态 VCRUNTIME140.dll，无 gdiplus.dll 直接导入。

桌面 EXE 12,673,536 B、服务 EXE 1,616,384 B、ZIP 5,858,817 B。
最终回执为 `package-b403de3/receipt.json`，汇总为 `verification-summary.json`，
源代码及测试计数检查为 `source-audit.json`，均位于上述 notes 目录。
ZIP SHA256：729A77750F55DE72A72A978A1BD1B1CF033A334AB0FD4E04D7F91CBB87265350。

本轮没有启动真实产品做人工界面观察，未改变用户数据或系统服务/网络。
收尾提交仅更新记录，不改变冻结包中的产品代码。
