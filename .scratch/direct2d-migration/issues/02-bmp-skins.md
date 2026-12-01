# BMP 皮肤迁移

Status: ready-for-agent
Type: task
Blocked by: 05

迁移 BMP 背景和文字到 Direct2D / DirectWrite。保留现有字体、颜色、布局和遮罩。测量与绘制使用同一文字引擎，继续按每个文字框独立决定是否减少速率小数位。验证四种对齐、96 / 144 / 192 DPI、空遮罩及皮肤切换。

## 实现

WIC 解码为冻结的预乘 BGRA；缓存 WIC bitmap render target 和 Direct2D 背景位图。字体以 points 转换成 DIP，并保留粗体、斜体、下划线与删除线。背景及文字都由 Direct2D / DirectWrite 绘制，最终 DIB 仅由 GDI 复制到现有 HWND。BMP 遮罩仍由 Win32 region 管理。

`windows-numerics = 0.3.1` 已存在于锁文件中，本次增加直接依赖以使用 Direct2D 绘制入口的坐标类型；同时启用既有 windows crate 的 WIC 功能。不增加图像处理框架或第三方解码器。

## 验证

BMP 在三种 DPI / 四种对齐的精度回退位图测试，以及 14 项原生切换和兼容回归已通过。这里完成的是离屏绘制和资产准备；按用户最新确认的选型，实时窗口仍需接入 issue 05 的 `IDCompositionSurface`，才能将本 issue 记为完成。
