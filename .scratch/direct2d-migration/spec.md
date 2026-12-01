# GDI → Direct2D + DirectWrite 分阶段迁移

用户要求新建分支，逐步迁移悬浮窗、皮肤和任务栏的绘制技术。

## 范围与顺序

1. 无皮肤悬浮窗：DirectWrite 文字测量，Direct2D 背景与文字，保留 HWND、双缓冲提交、窗口透明度与交互。
2. BMP 皮肤：迁移背景和文字，保留遮罩、字体样式、固定文字框、四种对齐及超宽速率减少小数位的行为。
3. PNG 皮肤：迁移图片解码与绘制，验证预乘 BGRA、每像素透明、整窗透明度和原图片布局。
4. 任务栏：迁移测量、文字、背景和图表，验证透明背景、预设、主题、悬停、右键及 Explorer 重启恢复。

每阶段独立验证，完成后更新对应 issue。已有 WinUI 3 页面继续使用 WinUI 渲染。

## 首阶段技术边界

- 复用 `windows = 0.62.2`，只启用 Direct2D / DirectWrite 功能；不增加包装 crate。
- `ID2D1DCRenderTarget` 接入现有 Buffered Paint DC。该互操作阶段仍依赖 GDI 的窗口提交，不宣称完成 GPU 呈现迁移。
- `IDWriteTextFormat` 同时用于宽度测量和绘制，字体保持 Segoe UI 16 DIP；测量宽度向上取整到物理像素。
- 窗口线程拥有工厂、文字格式、render target 和画刷。失败后同时丢弃 target 和画刷；`D2DERR_RECREATE_TARGET` 在本帧重试一次。
- 保留稳定宽度提示、两行列布局、整窗透明度、鼠标穿透、拖动、全屏隐藏、首次显示和 DPI 语义。
- 不修改采集、历史、设置格式及真实用户目录。不设置 `CARGO_INCREMENTAL`，沿用 Cargo 默认配置。

## 验证要求

- 实际 DIB 绘制覆盖 96 / 144 / 192 DPI，检查文字、边距和完整背景。
- 长数字变短后无旧文字残留；切换 DC、重建 target、DPI 变化后仍能绘制。
- 复用私有非输入桌面浮窗测试，核对首帧、无背景擦除刷新、透明度、BMP/PNG 切换、拖动、鼠标穿透和 DPI。
- 运行显示投影、皮肤兼容相关测试和 Clippy。

参考：[Direct2D 与 GDI 互操作](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-and-gdi-interoperation-overview)、[设备资源重建](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-quickstart)。
