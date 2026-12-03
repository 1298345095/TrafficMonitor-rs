# GDI → Direct2D + DirectWrite 分阶段迁移

## 当前状态（2026-12-02）

当前分支已完成保留显示的实时绘制迁移：普通悬浮窗、BMP/PNG 皮肤、任务栏监控与排行入口共用 D3D11 / DXGI / Direct2D DeviceContext / `IDCompositionSurface`。后续 focused crates 迁移已让这些场景通过 `windows-canvas::DrawingSession` 绘制。原生设备创建保留较低 feature level 与 WARP 回退，DirectWrite 保留 fallible 适配。

提交 `f9c1960` 删除旧 Win32 功能表单、原生标签/提示/预览及其回退路径，功能表单统一使用 WinUI；原先围绕原生 EDIT/STATIC 的待迁移范围已随这些窗口删除。以下阶段记录保留为历史，不代表当前仍存在这些窗口。

剩余 GDI 绑定用于原生输入区域、显示器/坐标和窗口失效区域管理；窗口像素采样与 GPU 读回只在测试夹具中使用。WIC 继续负责资源解码和软件离屏预览。当前清点与资源收尾见 [issue 19](issues/19-focused-rendering-completion.md)，详细边界见 [架构说明](../../docs/architecture.md)。

用户要求新建分支，逐步迁移悬浮窗、皮肤和任务栏的绘制技术。

## 范围与顺序

构建策略：按用户后续要求，开发、验收和正式打包均沿用 Cargo/rustc 默认动态 MSVC CRT，不再添加静态 CRT 参数。早期冻结日志及包回执中的静态构建标志仅记录当时的产物，不作为后续构建命令。

1. 无皮肤悬浮窗：DirectWrite 文字测量，Direct2D 背景与文字，迁入 D3D11 / DXGI / DirectComposition GPU 呈现，保留 HWND、透明度与交互。
2. BMP 皮肤：迁移背景和文字，保留遮罩、字体样式、固定文字框、四种对齐及超宽速率减少小数位的行为。
3. PNG 皮肤：迁移图片解码与绘制，验证预乘 BGRA、每像素透明、整窗透明度和原图片布局。
4. 任务栏：迁移测量、文字、背景和图表，验证透明背景、预设、主题、悬停、右键及 Explorer 重启恢复。

每阶段独立验证，完成后更新对应 issue。已有 WinUI 3 页面继续使用 WinUI 渲染。

后续正常路径清理见 [issue 11](issues/11-wic-masks-and-icons.md)：BMP 遮罩解码与
缩放迁入 WIC，沿用 RGB 均值大于 128、忽略 Alpha、空遮罩矩形回退和原生区域
所有权。缩放使用 WIC Fant；区域由已有 Mask/Region 适配器一次生成和安装。
现代界面的 HICON 转 PNG 同步改用 WIC，保留透明度和借用图标的生命周期，移除
桌面包的 GDI+ feature。不改变 DirectComposition 实时后端；旧原生回退界面的
文字绘制、原生控件及 Win32 区域管理仍然保留。

[issue 12](issues/12-native-ranking.md) 继续将原生 Top 5 正文迁入同一 GPU 后端。
Scene 冻结排行文字与图标输入，DirectWrite 同时负责速率宽度、对齐、省略与文字
绘制；WIC 图标上传为预乘 BGRA，纹理随 Surface generation 失效并按当前榜单裁剪。
含原生 BUTTON 的排行窗口保留系统重定向表面，使用 below-children 合成层，避免
破坏子控件的 GDI 绘制。普通浮窗与任务栏继续使用原有 above-children 层及各自
窗口样式。排行首次显示前提交 GPU 帧，HWND 销毁前解除合成绑定。

[issue 13](issues/13-appearance-preview.md) 将任务栏原生外观预览也改为独立 GPU
子 HWND，复用 taskbar::paint 的测量、背景、文字和图表。删除旧 draw_preview
HDC 入口及 WIC→CopyPixels→SetDIBitsToDevice 提交；下文关于该 HDC 适配的说明
仅记录早期实现。子窗口不参与真实任务栏空间租约或采样；父窗口保留原生控件和
系统重定向，预览自身使用无重定向的 composition 窗口。隐藏页面延迟初始化 GPU，
显示父窗口前提交首帧，父/子窗口销毁时解除合成绑定。

[issue 14](issues/14-directwrite-status.md) 将详情顶部状态文字的测量和绘制一起
迁移到 DirectWrite/DirectComposition。标准 STATIC 继续承载文本、字体消息和
可访问名称；有类型的 StatusLabel owner 管理子类、合成表面和销毁。HFONT/LOGFONT
仅用于字体元数据兼容，不再用 HDC/DrawTextW 测量状态。状态高度与字形使用同一
字体及换行规则，主题同步自详情窗口，隐藏时延迟初始化 GPU。原生只读 EDIT、列表
和按钮继续保留系统绘制及选择/复制行为。

[issue 15](issues/15-metric-canvas.md) 将原生主监控窗口的六处 STATIC 文字集中到
一个 below-children GPU 画布。每个标签保留标准 HWND、直接父窗口、控件 ID、
文本/字体消息和 DPI 布局适配；同一帧冻结其实际矩形和字体后统一绘制，并分别
裁剪。隐藏标签不绘制，全部隐藏时解除合成绑定，不创建逐标签的图形设备。
连接选择框、接口说明 EDIT 和其他原生设置控件继续保留系统绘制。

[issue 16](issues/16-dialog-labels.md) 通过共同的 install_children 入口接管其他
原生对话框的普通 SS_LEFT 标签。原 HWND、ID、原文、字体和布局基准保留；编辑框
与特殊 STATIC 继续系统绘制。共享画布支持自动父窗口生命周期，并复用已有主监控
画布。采用原生颜色/背景刷元数据，保留快捷键前缀和长单词裁剪。

批量接管的画布使用 above-children 层，避免原生分组框遮住标签；每个标签按当前
Z 序减去上层原生控件的矩形，分组框不遮挡内部标签，同组 GPU 标签从低到高绘制。
表面其余部分保持透明，按钮、编辑框、组合框及 GPU 预览继续显示。颜色桥接仅
读取 WM_CTLCOLORSTATIC/HDC 元数据，不使用 GDI 测量或绘制字形。

## 正式后端（用户已确认）

[issue 18](issues/18-details-background.md) 将原生进程详情父窗口的背景填充也迁入
共享 Surface 的 below-children 层。背景在首次显示前提交，颜色/尺寸/DPI 变化
或设备失效时更新，稳定采样复用已提交画面。父窗口继续保留系统重定向，列表、
只读 EDIT、按钮及其主题刷/字体仍由系统绘制；上层标签画布可以同时存在。
正常 WM_ERASEBKGND/WM_PAINT 不再使用 HDC 填充背景，GPU 提交失败时保留窗口
类原有的系统背景处理；WM_NCDESTROY 先解绑自有背景目标再结束窗口。

[issue 17](issues/17-hover-tip.md) 将原生回退排行的悬停文字提示迁入共享 GPU
后端。独立非激活 HWND 使用 DirectWrite 测量并冻结文字、系统提示字体、颜色、
DPI 和工作区预算，再通过 IDCompositionSurface 提交背景、边框与字形；不再
创建系统 tracking tooltip 或使用其 GDI 字形布局。保持 500ms 延迟和切换 anchor
重置、499 UTF-16 单元上限、字面前缀、长文字换行、工作区避让和 owner 生命周期。
标准 HWND 辅助功能对象由系统注解服务设置为 tooltip 角色，名称继续通过
WM_GETTEXT 提供；销毁时清除注解并在 HWND 结束前解除合成绑定。排行的避让
同时识别 GPU 提示和其他控件保留的系统 tooltip。WinUI 提示卡保持现有实现。

使用 D3D11 + DXGI + DirectComposition，配合 Direct2D DeviceContext 与 DirectWrite。针对小面积、低频更新窗口，实时绘制目标采用 `IDCompositionSurface`，不使用交换链或 `HwndRenderTarget`。更新内容时调用 Surface `BeginDraw`，取得临时 `ID2D1DeviceContext`，处理返回的像素偏移、DPI 和更新区域裁剪，再 Surface `EndDraw`、设备 `Commit`。

创建 DirectComposition 设备时传入 `ID2D1Device`；该上下文已经开始绘制，不能再调用它自己的 `BeginDraw` / `EndDraw`，也不能跨更新保存它。首版更新整个小窗口，暂不引入局部更新规划。图像和缓存资源的 GPU 版本按设备 generation 区分。

硬件优先，D3D11 设备创建失败时使用 WARP。普通模式的透明度由合成效果控制，纹理采用预乘 BGRA，窗口使用 `WS_EX_NOREDIRECTIONBITMAP`。鼠标穿透模式保留 Win32 layered / transparent 输入语义及整窗透明度；此时合成效果保持 opacity=1，避免双重淡化。GPU 提交后重新应用输入标志，画面继续由 `IDCompositionSurface` 绘制，没有应用侧 CPU 位图帧复制。

WIC 用于图像解码和离屏预览。普通窗口、BMP、PNG 皮肤与任务栏均已使用同一实时 GPU 后端；实现及验证见 [issue 03](issues/03-png-skins.md) 与 [issue 04](issues/04-taskbar.md)。PNG 输入 region 合并缓存的背景 Alpha 与 DirectWrite 字形覆盖，并与可选 BMP 遮罩取交集。字形保留一个物理像素的保守命中边缘，避免抗锯齿与基线舍入差异裁掉可见笔画；全透明 PNG 使用空 region。实时绘制不分配整帧 CPU 色彩图或读取 GPU 纹理。

任务栏保留经典/原生桥接 HWND 的布局与空间租约。透明背景保存格式保持兼容，绘制时转换成背景 Alpha=0，前景不再受颜色键影响。监控与排行入口使用非 layered 的 composition 子窗口，并用 `WS_EX_TRANSPARENT` 保持下方 Shell GDI 背景可补绘；透明空白处仍保留矩形原生命中，不再需要近透明输入覆盖窗口。首次实际观察发现并修复的旧图标背景残留见 [issue 06](issues/06-taskbar-backdrop.md)。任务栏 HDC 预览是 WIC 离屏适配，背景显示所选 RGB；它不参与实时提交。宿主代际替换/重建已经由私有桌面 fixture 覆盖；修复候选的实际显示与鼠标操作已获用户确认，真实 Explorer 重启及稳定宽度复核已通过。

Explorer 恢复时通知区逐步扩展通过宿主布局事件响应。任务栏显示订阅当前 Shell 进程的位置事件，成功布局后的宿主或按钮矩形失效时，先隐藏自有显示区并异步请求原有协调入口重排，避免等待下一次 250ms 轮询。hook 生命周期归 UI 线程的 view/state 所有；用户确认真实恢复过程中短暂隐藏但已无重叠，见 [issue 07](issues/07-shell-layout-events.md)。

速率数值区按设定位数和当前 formatter 可产生的全部单位预留空间，DirectWrite 使用实际字体测量候选并取最大宽度。采样/不可用文字也纳入预算；超出设定位数的实际值继续允许扩宽。真实桌面 1412 个位置样本（92 组不同读数）均保持 302px，用户确认文字完整、左边缘稳定。任务栏阶段已完成，包源提交 `252dbef`，详见 [issue 08](issues/08-stable-rate-width.md)。

不透明背景的旧 Clear 表达式存在调用方 FFI 生命周期错误：if 分支尾部创建的颜色临时值转换为裸指针后，在进入 API 前已失效。首轮 `188c5df` 的显式矩形填充绕开了该表达式；根因调查后改为拥有颜色值的 local，恢复直接 Clear 并移除额外绘制。黑/白/透明三组 Release 实屏取样均通过；没有“不透明背景不能使用 Clear”的平台限制结论。详见 [issue 10](issues/10-clear-root-cause.md) 与 [研究笔记](clear-contract-research.md)。

## 已提交的早期 DC 过渡阶段

- 复用 `windows = 0.62.2`，只启用 Direct2D / DirectWrite 功能；不增加包装 crate。
- `ID2D1DCRenderTarget` 接入现有 Buffered Paint DC。该互操作阶段仍依赖 GDI 的窗口提交，不宣称完成 GPU 呈现迁移。
- `IDWriteTextFormat` 同时用于宽度测量和绘制，字体保持 Segoe UI 16 DIP；测量宽度向上取整到物理像素。
- 窗口线程拥有工厂、文字格式、render target 和画刷。失败后同时丢弃 target 和画刷；`D2DERR_RECREATE_TARGET` 在本帧重试一次。
- 保留稳定宽度提示、两行列布局、整窗透明度、鼠标穿透、拖动、全屏隐藏、首次显示和 DPI 语义。
- 不修改采集、历史、设置格式及真实用户目录。不设置 `CARGO_INCREMENTAL`，沿用 Cargo 默认配置。

早期 DC 阶段的回执位于 issue 01；后续普通悬浮窗 GPU 阶段位于 issue 05。以下 DC 内容记录历史实现，不再是正式后端选型。

## 验证要求

- 实际 DIB 绘制覆盖 96 / 144 / 192 DPI，检查文字、边距和完整背景。
- 长数字变短后无旧文字残留；切换 DC、重建 target、DPI 变化后仍能绘制。
- 复用私有非输入桌面浮窗测试，核对首帧、无背景擦除刷新、透明度、BMP/PNG 切换、拖动、鼠标穿透和 DPI。
- 运行显示投影、皮肤兼容相关测试和 Clippy。

GPU 阶段改用真实 GPU 纹理读回验证文字、预乘 Alpha、96 / 144 / 192 DPI、尺寸变化和资源重建；分别运行硬件和 WARP 后端。模拟设备丢失 HRESULT 的测试明确标注为故障注入，不声称真实重置过显卡驱动。输入桌面上的渲染 fixture 只创建隐藏窗口；可见窗口交互继续使用私有非输入桌面。

WM_PAINT 检查 D3D11 与 DirectComposition 设备状态；读数相同但资源失效时也重新提交当前显示快照。PNG 已删除旧 GDI+/DIB/ULW 实时路径，三个悬浮窗外观共用恢复与提交策略。

参考：[Direct2D 与 GDI 互操作](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-and-gdi-interoperation-overview)、[设备资源重建](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-quickstart)。

正式后端参考：[Surface::BeginDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)、[DCompositionCreateDevice2](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-dcompositioncreatedevice2)。
