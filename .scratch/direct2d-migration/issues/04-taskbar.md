# 任务栏绘制迁移

Status: resolved
Type: task
Blocked by: 03

使用 issue 05 的 `IDCompositionSurface` 迁移文字、背景、状态图表及排行区域，不能用 DC target 作为实时后端。保留任务栏 HWND、布局、预设和主题语义，将保存的透明背景设置映射为 GPU Alpha；验证抗锯齿边缘，避免文字笔画被透明键吃掉。覆盖监控项排列、悬停与右键、DPI、Explorer 重启恢复。完成后清点可删除的 GDI/GDI+ 依赖与旧代码。

## Answer

经典任务栏与原生桥接任务栏的实时显示均改用既有 D3D11 / DXGI / Direct2D / DirectWrite / `IDCompositionSurface` 链。窗口保留 `WS_CHILD` 与原宿主预留/恢复协议，呈现样式改为 `WS_EX_NOREDIRECTIONBITMAP`。文字与图表直接绘入 GPU surface，完整首帧提交后再显示；更新、重排、字体改变和 HWND 重建均提交当前快照，WM_PAINT 验证更新区并在设备失效时重建。没有实时 DC target、DIB 帧或 GDI 窗口提交。

字体 points 转 DIP，测量与绘制使用同一 DirectWrite text format，宽度向上取整为物理像素。保留水平/两行/竖向布局、标签及数值颜色、独立数值矩形、长进程名省略、字体样式、原生单位和点击矩形。条形、滚动曲线、缺失样本断线与虚线边框改由 Direct2D 绘制；绘制只读取已完成的图表 observation。

保存格式中的 `background == transparent` 仍表示透明背景，但现在映射为背景 Alpha=0，不再用颜色键删除整张画面的同色像素。文字和图表保留各自 Alpha，包括与旧透明键颜色相同的笔画及灰度抗锯齿边缘。非 layered 的 composition 子窗口在透明空白处仍保留 USER 矩形命中，因此删除旧 Alpha=1 输入覆盖窗口，`interaction_window()` 直接返回可见监控 HWND。独立排行入口也改为完全透明的 GPU surface，不再绘制近透明黑色 GDI 底图。

`draw_preview(HDC, ...)` 保留公开接口，通过 WIC bitmap render target 调用同一个 Direct2D 场景后同步复制到预览 DC。为兼容既有设置预览，它仍显示所选背景 RGB；这条离屏适配不参与实时任务栏呈现。

## 验证

2026-12-01：109 项相关测试通过。

- 56 项私有非输入桌面任务栏集成测试：经典/原生宿主、预设反复切换、字体和单位、横向/竖向布局、透明空白处原生命中、排行区域、悬停模型、右键/双击/进程方向消息、忙指针隔离、DPI awareness 上下文、自动隐藏位移、目标切换、宿主代际替换、窗口重建与空间释放。
- 9 项任务栏单元测试：其中 4 项通过实际 composition GPU 纹理读回验证硬件/WARP、96/144/192 DPI、预设背景 Alpha、同透明键颜色的前景、预乘和灰度边缘、连续/恒定读数的各 100 次更新、旧数字清除、设备重建、长名称省略、点击半区与图表缺失样本断线；另 5 项覆盖目标解析。
- 28 项外观、预览、导入与任务栏目标集成回归，以及 16 项悬浮窗/皮肤/合成后端回归通过。
- 旧 `GetDC`/`BitBlt` 取样只读取 GDI 重定向内存，不能证明 GPU 呈现，已将对应颜色和连续更新检查移到 GPU 纹理读回；原生交互/生命周期检查继续使用真实 Win32 fixture。纹理读回不等同于实际显示器上的 DWM 最终画面取样。
- `cargo check --all-targets --locked` 通过，仍有既有 `disable_process_lookups_for_test` 未使用警告。`cargo clippy --lib` 沿用 issue 05 的既有警告抑制后通过；格式与 diff 检查通过。

宿主重建与恢复覆盖的是私有桌面 fixture，没有重启用户的真实 Explorer。本轮也未运行真实产品 UI、修改用户设置或操作服务/网络。真实桌面的视觉及 Explorer 重启观察留作人工验收，不声称已完成该项。

## 旧代码与依赖清点

删除任务栏的 HFONT/GDI 测量、DrawText、GDI 图表、Buffered Paint 实时提交、layered 颜色键设置，以及旧输入覆盖窗口及其资源管理代码。没有新增依赖，复用既有 windows-rs 与共享 GPU 后端。

`Win32_Graphics_Gdi` 仍用于 Win32 更新区验证、坐标转换、BMP 遮罩及预览 DC 等原生边界；`Win32_Graphics_GdiPlus` 仍由 `modern_dialogs/icons.rs` 的 HICON→PNG 适配使用，所以这些 Cargo features 保留。没有扩大到已迁移 WinUI 页面的图标处理或其他原生控件。

继续使用固定 E: target 与 Cargo 默认增量设置。

## Comments

2026-12-01 首轮实际桌面观察发现透明区域保留旧应用按钮画面，重新打开验收；诊断和修复见 [issue 06](06-taskbar-backdrop.md)。原 109 项测试与代码迁移记录保留，不代表此次实际验收通过。

2026-12-01 用户确认 issue 06 候选已无背景残留，真实 Explorer 重启后可恢复且稳定更新；通知区逐个恢复时仍会短暂重叠，追踪于 [issue 07](07-shell-layout-events.md)。继续保持 claimed，尚未记录完整实机 PASS。

2026-12-01 用户确认事件响应版恢复过程中短暂隐藏但已无重叠，issue 07 resolved；新增速率单位切换引发的宽度变化，见 [issue 08](08-stable-rate-width.md)。

2026-12-01 宽度修复版实机观察通过，issue 08 resolved。任务栏阶段已完成：实际透明背景、悬停/右键入口、Explorer 恢复、稳定宽度均有本轮或前轮观察记录。恢复时采用短暂隐藏后异步重排；不将该行为描述为无中断恢复。最后验证程序已正常退出，租约释放，日常用户数据校验未变化。包源提交 `252dbef`，回执与证据见 issue 08。

2026-12-01 用户补充关闭透明后背景仍透明，重新打开实机验收，追踪 [issue 09](09-opaque-taskbar-background.md)。前轮透明模式与恢复记录不覆盖这个新发现的不透明背景问题。

2026-12-01 issue 09 修复版实机核验完成：黑白不透明背景、透明背景和实际开关往返均通过；用户确认黑底与文字正常。验证版正常退出、空间租约释放、日常数据哈希未变化。任务栏阶段重新记为 resolved，最终代码与 ZIP 源提交为 `188c5df`。
