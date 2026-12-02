# PNG 皮肤迁移

Status: ready-for-agent
Type: task
Blocked by: 02

迁移 GDI+ 图片与文字绘制，保留原图内容、布局和中心裁剪规则。实时输出改用预乘 BGRA 的 `IDCompositionSurface`，WIC bitmap target 只承担离屏预览。先处理 PNG 透明区域的命中兼容，再切换实时后端。验证半透明边缘、文字抗锯齿、整窗透明度、DPI、精度回退和 PNG/BMP/普通外观切换。

## 当前准备

离屏 `LegacySkin::render_png` 已接入 WIC / Direct2D / DirectWrite，与 BMP GPU 皮肤共享背景和文字布局代码；透明度、中心裁剪、逐项字体颜色和数值格式的回归已通过。实时 PNG 仍使用原 `PngRenderer` 和 ULW。后续复用 `skins/direct2d::Renderer::draw_gpu`，处理透明区输入后再移除旧实时路径。
