# PNG 皮肤迁移

Status: ready-for-agent
Type: task
Blocked by: 02

迁移 GDI+ 图片与文字绘制，保留原图内容、布局和中心裁剪规则。输出仍需满足 UpdateLayeredWindow 的预乘 BGRA 约定；验证半透明边缘、文字抗锯齿、整窗透明度、DPI、精度回退和 PNG/BMP/普通外观切换。
