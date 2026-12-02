# Direct2D 迁移

## Notes

此前的悬浮窗、皮肤与任务栏 GPU 迁移和后续修复见 [spec](spec.md) 及 issues 01–10。

## Decisions-so-far

- [11-wic-masks-and-icons](issues/11-wic-masks-and-icons.md) 已完成：正常路径的
  BMP 遮罩和 HICON 转 PNG 改用 WIC，删除 GDI+ feature。冻结实现 a177898，
  94 项测试、全目标编译与 52 文件正式包核验通过；桌面导入表不含 gdiplus.dll。

## Fog

旧原生回退界面的 GDI 绘制尚未迁移；Win32 输入区域仍使用原生 region API。
