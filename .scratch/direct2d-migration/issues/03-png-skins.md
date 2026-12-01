# PNG 皮肤迁移

Status: ready-for-agent
Type: task
Blocked by: 02

迁移 GDI+ 图片与文字绘制，保留原图内容、布局和中心裁剪规则。实时输出改用预乘 BGRA 的 `IDCompositionSurface`，WIC bitmap target 只承担离屏预览。先处理 PNG 透明区域的命中兼容，再切换实时后端。验证半透明边缘、文字抗锯齿、整窗透明度、DPI、精度回退和 PNG/BMP/普通外观切换。
