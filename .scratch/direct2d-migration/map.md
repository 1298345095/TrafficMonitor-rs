# Direct2D 迁移

## Notes

此前的悬浮窗、皮肤与任务栏 GPU 迁移和后续修复见 [spec](spec.md) 及 issues 01–10。

## Decisions-so-far

- [11-wic-masks-and-icons](issues/11-wic-masks-and-icons.md) 已完成：正常路径的
  BMP 遮罩和 HICON 转 PNG 改用 WIC，删除 GDI+ feature。冻结实现 a177898，
  94 项测试、全目标编译与 52 文件正式包核验通过；桌面导入表不含 gdiplus.dll。
- [12-native-ranking](issues/12-native-ranking.md) 已完成：原生 Top 5 正文改用
  DirectWrite/Direct2D 和 below-children 合成层。原生控件保留系统重定向，首帧在
  显示前提交。冻结实现 e8bfc72；95 项回归与 GPU 测试、全目标编译、正式包通过。
- [13-appearance-preview](issues/13-appearance-preview.md) 已完成：原生任务栏外观
  预览改为独立 GPU 子窗口，移除 WIC→HDC 复制和旧 draw_preview API；保留 RGB
  预览、草稿/保存、字体/预设/图表及 DPI 行为。冻结实现 b403de3；109 项测试、
  全目标编译和 52 文件正式包核验通过。
- [14-directwrite-status](issues/14-directwrite-status.md) 已完成：详情顶部状态
  测量及绘制统一到 DirectWrite/DirectComposition，保留标准 STATIC 文本/字体
  消息和可访问名称；消除临时 atlas 位置影响基线的问题。冻结实现 dd41618；
  106 项回归、五档 DPI 的硬件/WARP GPU 像素、全目标编译和 52 文件正式包通过。
- [15-metric-canvas](issues/15-metric-canvas.md) 已完成：原生回退主监控窗口的
  六处标签共用 below-children GPU 画布，保留直接父子关系、ID、文本/字体、DPI
  布局和原生可复制 EDIT；隐藏标签移除，全部隐藏时不占用 GPU 设备。
  冻结实现 05633fc；151 项回归通过、1 项沿用原 ignored 标记，五档 DPI 的
  硬件/WARP、全目标编译和 52 文件正式包通过。

## Fog

原生文本控件缓冲、系统控件字体/背景与 Win32 输入区域管理仍保留。
尚未做新一轮真实桌面人工观察。
