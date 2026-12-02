# 原生监控显示采用 Direct2D、DirectWrite 和系统 Composition

用户授权在独立分支实施现代渲染迁移，并要求暂不创建或合并 PR。此决定细化 ADR 0008 的原生任务栏与皮肤窗口边界，继续遵循 ADR 0010 的显示投影、采样与原生资源所有权。

## 实现选择

采用微软 `windows-canvas`、`windows-composition` 0.101.0，系统后端为 `Windows.UI.Composition`。使用 `windows_graphics` 别名引入同代官方 `windows` bindings；现有 0.62.2 Win32 所有者仅向 graphics 边界传递原始 HWND、整数尺寸、DPI 和 COLORREF。接口在边界转换错误，不跨版本传递 COM 接口。

已评估 `windows-text` 0.101.0：其格式与布局构造会 unwrap 原生失败；现有视图需要 Result 错误语义，因此 `graphics/text.rs` 通过同代官方 DirectWrite 类型提供薄适配。字号、对齐、裁剪、字体样式和度量共用 DirectWrite；字体随视图和皮肤所有者复用，每个 Font 最多缓存 128 项动态文字布局。canvas 的设备、绘制 session、GPU bitmap 和离屏读回继续复用。

canvas 的图片解码 helper 在线程局部变量中缓存 WIC factory，其生存期可能超过本模块拥有的 COM apartment。`graphics/image.rs` 因此使用局部持有的 WIC factory、decoder 和 converter，在缓存未命中时解码图片，再交给 canvas 上传 bitmap；这些 COM 接口在本次解码结束时释放，GPU bitmap 则归共享设备缓存所有。

BMP 皮肤沿用原有 SRCCOPY 的不透明背景语义，透明形状由独立 mask/region 决定。WIC 会保留部分 V5 BMP 的源 alpha（见 [BMP codec 文档](https://learn.microsoft.com/en-us/windows/win32/wic/bmp-format-overview)），因此 BMP 背景使用显式 opaque 上传：先解码 straight BGRA，再通过 bitmap 的 Ignore alpha 模式绘制。PNG 继续使用 PBGRA。两种策略分别缓存，避免同一路径复用错误的 alpha 资源。

`windows-composition` 的 queue helper 没有 shutdown 入口，因此 `graphics/runtime.rs` 自己持有系统 DispatcherQueueController。初始化使用当前线程和 DQTAT_COM_NONE，自己持有的 queue 在结束时 ShutdownQueueAsync，并继续泵消息直到完成；借用的 queue 由原所有者关闭。Runtime 和每个 target 用 Rc 固定在同一 UI 线程，COM apartment 最后释放。

## 呈现与输入

| 视图 | 内容生成 | 呈现 |
| --- | --- | --- |
| 任务栏显示 | DirectWrite、Direct2D | 自有 child HWND、NOREDIRECTIONBITMAP、Composition surface |
| 普通悬浮窗、BMP 皮肤 | DirectWrite、Direct2D、WIC bitmap | Composition；BMP mask 继续控制窗口 region |
| PNG 皮肤、鼠标穿透模式 | 同一 DirectWrite/Direct2D 绘制入口 | 离屏 BGRA、DIB 拷贝、UpdateLayeredWindow |
| 既有 HDC 预览 | 同一布局与 Direct2D 离屏入口 | 像素拷贝到已有预览控件 |

PNG 和穿透模式保留 layered 呈现，以维持零 alpha 像素的命中孔洞及跨进程鼠标穿透。该兼容路径仍有 GPU 读回与 CPU 拷贝；后续直接 Composition 呈现须以真实桌面输入验证为依据。普通 Composition 路径的整体透明度通过 visual opacity 设置。任务栏透明空白区继续由现有 alpha=1 输入 sibling 接收 hover、右键与双击。

浮窗在整个 HWND 生命周期保留创建时的 `WS_EX_NOREDIRECTIONBITMAP`。两种 presenter 都由应用显式提供画面，切换时只增减 `WS_EX_LAYERED`，输入设置独立控制 `WS_EX_TRANSPARENT`。`SetWindowLongPtrW` 使用返回值与 LastError 联合检查，切换失败进入既有回滚路径；回归测试覆盖普通、PNG、BMP、穿透及恢复时的样式位。

## 帧、DPI 与恢复

布局和 DirectWrite 使用 DIP；HWND、surface 和根 visual 使用物理像素。每次绘制显式设置 D2D 96 DPI、DIP 单位和灰度文字抗锯齿，由绘制入口应用一次 dpi/96 缩放，canvas session 继续组合本次 atlas offset。图片和目标使用预乘 BGRA，画刷颜色保持 straight RGBA。

每个 Composition target 保留 front/back 两块小 surface。完整 back 绘制成功后才替换 visual brush，绘制错误保留上一张已提交画面。resize 在下一次 back 绘制前完成。任务栏 submitted frame 同时保存内容、历史、字体、几何与点击项目；pending 内容在提交前不替换命中布局。重绘和离屏检查只读取 GraphHistory，采样仍由 observation 推进。

任务栏 WM_PAINT 验证更新区域并标记 dirty，desktop 消息分发完成后提交。相同显示内容与历史复用已提交帧；原有宿主检查 timer 继续运行。浮窗借助同线程的值消息和显式 render_pending 合并绘制，布局在调用可能同步重入的窗口 API 前释放 RefCell 借用。

设备失效由 draw 错误以及 ID3D11Device4 的 device-removal event 发现。消息循环用零等待检查事件，UI owner 替换 D3D/D2D device、清除设备缓存、重注册通知并标记所有 target 重绘。Explorer 导致 HWND 失效时仅重建对应窗口目标，继续保留业务数据和共享设备。

验证入口和真实桌面待验收项见 [现代渲染验证](../testing/modern-rendering.md)。
