# 迁移原生回退悬停文字提示

Status: resolved
Type: task

将原生回退排行的 tracking tooltip 改为现有 DirectWrite/Direct2D +
D3D11/DXGI/DirectComposition Surface 绘制的非激活提示。复用现有 windows
依赖与 GPU 后端，不改 WinUI 提示卡、采样、服务、用户设置或网络。

保留 500ms 延迟、切换 anchor 重置、499 UTF-16 单元且不截断代理对、字面 &、
换行与长文字换行、工作区夹紧、owner 和无激活语义、稳定观察不重画/重复显示、
变化文字及时更新、隐藏与销毁。跟随 anchor DPI 与系统提示字体和高对比度颜色。
现有避让逻辑同时识别新的 GPU 提示和其他系统 tooltip。

测试通过私有非输入桌面核验真实 HWND 行为，并用硬件/WARP GPU 纹理读回核验
字体、布局、背景、DPI 与重建。保留原测试行为断言，用同等窗口/文字/更新契约
替换只适用于 TTM 消息的实现断言。开发沿用固定 E: target 和 Cargo 默认配置。

## 实现与验证

原有 `process_ranking_window/native_tip.rs` 已删除，回退排行转用桌面库的
`native_tooltip::NativeTip`。稳定 Box 管理 HWND 回调所需状态；owner 先销毁时
在 WM_NCDESTROY 解除合成、清除系统辅助功能注解并将 HWND 置空；tip 先销毁时
则从 Drop 正常销毁窗口。没有跨窗口回调保留可变借用或文本裸指针。

DirectWrite 用系统 lfStatusFont 元数据创建实际字体格式，测量与绘制使用同一个
layout。最大宽度为 480 DIP，实际尺寸受 anchor monitor 的工作区及边距限制；
保留字面 &、换行、长词换行和 UTF-16 单元上限。背景/文字/边框取系统提示颜色，
跟随系统主题和高对比度。首帧先提交再无激活显示，稳定内容和位置复用已提交画面。
字体、DPI、颜色、工作区或设备变化重新提交；文字变化同步更新标准窗口原文。

复用 windows 与既有 Surface，不新增 crate。新增的 Ole/Variant Windows features
用于 IAccPropServices 的 tooltip 角色注解；没有扩展 collector 依赖。其他控件
自带的标准 tooltip 仍保留，排行避让同时识别两类提示，避免误选列表的隐藏提示。

156 项不重复回归通过：桌面库 106 项、controller/退出 37 项、GPU tooltip 原生
窗口 1 项、排行窗口 1 项、共享主题 3 项、排行交互 8 项；1 项既有 WinUI fixture
沿用 ignored。GPU 测试覆盖 96/120/144/168/192 DPI、硬件/WARP、明暗颜色、
长文字、变短清除、字面 &、工作区预算和重建。私有非输入桌面验证 500ms 延迟、
切换 anchor、owner、无激活/无焦点变化、稳定更新、工作区夹紧、辅助功能角色/
名称以及两种销毁顺序。旧 TTM 消息断言替换为同等窗口/文字/可见性断言。

Clippy 完成，新增生产模块和定向 tooltip 集成测试无告警；其他模块既有告警
保留。全 workspace 所有目标编译通过，Cargo/CRT 配置保持默认。未启动真实产品
或修改日常数据、服务、网络。日志、脚本和冻结包根目录为
`E:/RIIR/TrafficMonitor-rs-notes/hover-tip-20261202/`。

系统提示字体契约见
[NONCLIENTMETRICSW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-nonclientmetricsw)，
辅助功能注解与清理见
[SetHwndProp](https://learn.microsoft.com/en-us/windows/win32/api/oleacc/nf-oleacc-iaccpropservices-sethwndprop)、
[ClearHwndProps](https://learn.microsoft.com/en-us/windows/win32/api/oleacc/nf-oleacc-iaccpropservices-clearhwndprops)。

## Answer

已在 `codex/directwrite-hover-tip` 完成，冻结实现提交为
5565dc7dcea789c965a32e061cfc503a576cded1。正式包为
`package-5565dc7/TrafficMonitor-rs-0.1.0-5565dc7dcea7-1796234667261-windows-x64.zip`，
共用 core Build ID 为 `0.1.0-5565dc7dcea7-1796234667261`。

52 个文件的 ZIP/解压哈希、双产品 Cargo JSON 的 core Build ID 来源、EXE/PDB
GUID+age、外置符号哈希均通过。两个 EXE 直接导入动态 VCRUNTIME140.dll，
没有 gdiplus.dll 直接导入或静态 CRT 参数。桌面 EXE 12,803,584 B，服务 EXE
1,616,384 B，ZIP 5,918,042 B；ZIP SHA256 为
9148833B45EAF2D039F170630AC43E56F31CB9DAE03DEDD2036EF45CB03575BD。

回执、验证汇总和源码审计位于 notes 根目录及 `package-5565dc7/receipt.json`；
`verify-development.sh` 与 `verify_package.py` 保留可复核步骤。未启动真实产品做
人工观察；上一阶段的用户观察通过另记于 issue 16。本阶段保留原生编辑框、
特殊 STATIC、系统控件，以及字体/背景/输入区域兼容 API。收尾提交仅更新记录，
不改变冻结包中的产品源码。
