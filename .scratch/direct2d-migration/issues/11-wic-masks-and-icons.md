# 迁移正常路径中的皮肤遮罩与图标转换

Status: resolved
Type: task

用户要求继续迁移剩余 GDI。该阶段在三 package workspace 之后实施，优先处理正常
显示路径仍使用的 GDI/GDI+；原生回退窗口留待后续阶段。

复用现有 windows 0.62.2 的 WIC API，不引入第三方图片框架：WIC 已能解码并缩放
BMP、从 HICON 创建位图和编码 PNG，满足本阶段的格式、Windows 版本及所有权需求。
窗口区域仍通过已有 Mask/Region 适配器安装，DirectComposition 实时绘制保持原样。

保留 BMP 遮罩 RGB 均值大于 128、忽略 Alpha、空/缺失遮罩回退矩形、大小布局与
DPI 语义。以 WIC Fant 替代 GDI HALFTONE 缩放，验证区域的内外点、阈值和缩放；
验证图标的借用所有权、尺寸与半透明 Alpha，以及实际浮窗区域和既有 GPU 绘制回归。
删除生产代码中的 GDI+ 引用并移除桌面包的对应 feature，检查服务依赖边界。

不启动真实产品、不修改用户设置、系统网络或服务。开发与测试复用固定 E: target，
沿用 Cargo 默认增量行为和动态 CRT。

## 实现与测试

`floating/skin/mask.rs` 拥有缓存的 WIC 位图、工厂和线程 COM guard；读取时先去除
Alpha，再由 Fant scaler 缩放并按原整数 RGB 阈值生成 Mask。移除遮罩路径中的
LoadImageW/HBITMAP、内存 DC、StretchBlt 和逐像素 GetPixel。

`native_image::encode_icon_png` 将借用的 HICON 复制为 WIC 位图，再通过 Windows
PNG encoder 写入内存流。返回纯字节，COM 对象先于 apartment guard 释放；
WinUI 适配器继续返回原 EncodedImage 类型。桌面包显式启用 WIC 编码所需的
StructuredStorage feature，移除 GdiPlus feature；服务包依赖不变。

全 workspace 所有目标编译通过。94 项测试通过：desktop lib 79 项（包含新增
6 项），floating_window 4 项、legacy_skins 6 项、theme_skins 4 项、WinUI 图标
适配器 1 项。测试覆盖透明/半透明和旧 AND mask 图标、RGB 阈值与 Alpha 忽略、
图片源删除后的缓存、大小布局、缺失/空遮罩矩形回退和 96/144/192 DPI。
现有硬件/WARP GPU 绘制与私有非输入桌面浮窗回归也通过。

Clippy 命令完成，新增图像适配器没有告警；仓库既有告警保留，未新增 lint 抑制。

## 正式包核验

冻结实现为 a177898eb31847d1a14cbf7aad888581ffea8318，分支
codex/wic-native-images。Build ID 为 0.1.0-a177898eb318-1796221380977，
两个产品的 Cargo 消息均确认其来自同一 core。两个 EXE/PDB 的 GUID+age 通过，
符号外置；ZIP 解压清单的 52 个文件及 SHA256 通过。

桌面 EXE 导入表不再含 gdiplus.dll，仍含 gdi32.dll（保留的原生回退绘制和区域
管理）。两个 EXE 均保留动态 VCRUNTIME140.dll。服务单独的 feature 图没有 WIC、
GDI/GDI+、StructuredStorage、Reactor 或 HTTP/TLS 依赖；服务 EXE 仍为
1,616,384 B。桌面 EXE 为 12,662,272 B，ZIP 为 5,861,432 B。

收尾修改只更新记录，没有启动真实产品做人工观察，没有修改用户数据、系统网络、
服务或自启。最终三项遮罩测试在 Clippy 建议的等价切片写法调整后再次通过。

证据目录：`E:/RIIR/TrafficMonitor-rs-notes/wic-native-images-20261202/`。
主要文件为 `rendering-tests.log`、`winui-icon-adapter-test.log`、
`mask-tests-final.log`、`workspace-check.log`、`clippy-final.log`、
`source-audit.json`、`verification-summary.json` 及 `package-a177898/receipt.json`。

ZIP SHA256：3504187F75C34922F690832FFD4F1B94BE5D629AA3ACCD5FA6AE8991558ED215。

参考：[WIC 图标转换](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicimagingfactory-createbitmapfromhicon)、
[WIC 缩放](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicbitmapscaler-initialize)、
[编码提交顺序](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicbitmapencoder-commit)。
