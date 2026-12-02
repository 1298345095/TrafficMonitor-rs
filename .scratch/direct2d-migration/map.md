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

## Fog

任务栏旧外观预览仍有 WIC→HDC 适配；原生文本控件缓冲与系统控件字体保留。
Win32 输入区域继续使用原生 region API。尚未做新一轮真实桌面人工观察。
