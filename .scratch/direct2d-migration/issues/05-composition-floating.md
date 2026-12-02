# 普通悬浮窗的 GPU 合成呈现

Status: resolved
Type: task

## 目标

将 issue 01 的 DC 过渡路径替换为用户确认的 D3D11 / DXGI / DirectComposition。逻辑绘制目标使用 `IDCompositionSurface`，不以交换链作为正式后端。

## 实现

- 窗口线程独占设备、composition target、visual、opacity effect 和 logical surface；临时 D2D context 只用于当前一次 Surface 更新。
- 硬件优先，WARP 作为同一条 API 链的后备；设备丢失时释放整条链，只重建并重试一次。
- 完整处理 BeginDraw 返回的 atlas 像素偏移，转换为 DIP，并限制 Clear / glyph 到更新矩形。绘制失败同样配对 Surface EndDraw。
- 首帧在窗口显示前提交；读数相同时不重绘，普通窗口不再使用 Buffered Paint 或 CPU DIB 帧复制。
- 鼠标穿透保留 Win32 layered / transparent 输入语义和整窗 Alpha，合成效果在该模式下保持 opacity=1，避免双重淡化。GPU 提交后恢复输入标志，继续 GPU 绘制。保留托盘恢复、拖动、全屏隐藏和旧皮肤切换。
- WM_PAINT 查询 D3D11 / DirectComposition 设备状态；即使读数完全相同，失效资源也会触发当前快照重建。
- `rendering.rs` 共用 DirectWrite 字体和排版；WIC 皮肤资产与离屏 renderer 是后续皮肤 GPU 迁移的准备，当前皮肤仍不算已迁入实时 GPU 呈现。

## 验证

2026-12-01 已通过：6 项绘制单元测试及 29 项显示、浮窗、导入与皮肤兼容回归，共 35 项。

- 硬件 / WARP 路径分别验证预乘 Alpha 和四档合成透明度 API 提交。
- GPU 纹理读回验证 96 / 144 / 192 DPI、多列中文文字、尺寸变化及长读数变短后的背景清理。读回代码仅在 cfg(test) 中存在。
- 场景失败后依然结束 Surface 更新；下次重建能恢复相同图像。故障注入 `D2DERR_RECREATE_TARGET` 和 `DXGI_ERROR_DEVICE_REMOVED`，验证整链重建及最多一次重试，没有真实重置显卡驱动。
- 私有非输入桌面验证首帧、无背景擦除更新、四档透明度、BMP/PNG/普通模式切换、恢复、DPI，以及读数更新并 DwmFlush 后仍可命中鼠标穿透窗口下面的测试按钮。
- `cargo clippy --lib` 使用 issue 01 中的兼容与上游既有警告抑制后通过；完整严格 Clippy 的上游既有警告未修改。
- `cargo check --all-targets --locked` 通过；未修改的进程详情 fixture 仍有 `disable_process_lookups_for_test` 未使用警告。

未启动真实产品进程，没有修改真实用户设置、服务、网络或 TUN。已有 WinUI 页面不变。皮肤已完成 WIC 资产和离屏绘制准备，其实时 GPU 呈现及任务栏迁移继续由 issue 02–04 跟踪。

## Comments

后续 BMP 实时 GPU 呈现已完成，见 issue 02；PNG 和任务栏仍由 issue 03–04 跟踪。
