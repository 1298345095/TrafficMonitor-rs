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
- [16-dialog-labels](issues/16-dialog-labels.md) 已完成：其他原生对话框的普通
  STATIC 通过统一入口原 HWND 接管，复用父窗口共享画布，保留颜色刷、前缀、
  字体和布局；原生分组框/同级遮挡和 Z 序由冻结场景处理。自动画布随父窗口
  释放，typed 画布提前释放时恢复接管 HWND 的原生绘制。冻结实现 8914ea1；
  164 项回归、18 类窗口审计、全目标编译及 52 文件正式包通过，1 项沿用原 ignored 标记。

- [17-hover-tip](issues/17-hover-tip.md) 已完成：原生回退悬停文字提示迁入共享
  Surface，DirectWrite 同时测量/绘制，保留延迟、工作区夹紧、owner/无激活、
  字面前缀、系统字体/颜色和辅助功能 tooltip 角色。旧 tracking 实现删除，
  避让同时识别 GPU 提示与系统 tooltip。冻结实现 5565dc7；156 项回归、全目标
  编译和 52 文件正式包通过，1 项沿用原 ignored 标记。

- [18-details-background](issues/18-details-background.md) 已完成：原生进程详情的
  父窗口背景改用 below-children Surface，移除应用侧 FillRect；保留原生子控件
  和上层标签合成，首次显示前提交，稳定采样复用，尺寸/主题/DPI/设备变化更新。
  冻结实现 db505a2；156 项回归、18 类/298 控件审计、全目标编译和 52 文件正式包
  通过，1 项沿用原 ignored 标记。

- [19-focused-rendering-completion](issues/19-focused-rendering-completion.md) 已完成：
  确认保留实时显示已使用 Surface/Canvas，旧原生表单已删除；释放解码后的 WIC
  工厂，按需创建软件预览工厂，移除隐藏控制器背景刷。656 项 workspace 回归通过，
  8 项沿用原 ignored 标记，全目标严格 Clippy 通过。

## Fog

旧 Win32 功能表单与原生 EDIT/STATIC 已由 `f9c1960` 删除，阶段 12–18 中的专用窗口不再是当前迁移对象。没有剩余的应用侧实时 GDI 像素绘制；必要的 Win32 输入区域与窗口管理继续保留。
