# BMP 皮肤迁移

Status: resolved
Type: task
Blocked by: 05

迁移 BMP 背景和文字到 Direct2D / DirectWrite。保留现有字体、颜色、布局和遮罩。测量与绘制使用同一文字引擎，继续按每个文字框独立决定是否减少速率小数位。验证四种对齐、96 / 144 / 192 DPI、空遮罩及皮肤切换。

## 实现

实时窗口已接入 issue 05 的 `IDCompositionSurface`，背景与文字直接由 Direct2D / DirectWrite 绘制；不再生成 CPU 色彩帧或通过 GDI 复制到窗口。冻结的 WIC 图片按 GPU 设备的规范 COM identity 与 generation 缓存，DPI、布局、读数和字体改变时复用纹理；设备重建后重新上传。

BMP 背景保持旧版不透明 RGB 语义，忽略未使用的 Alpha，避免预乘造成颜色变暗。遮罩继续由 Win32 region 管理；字体保持 points 到 DIP 的转换、粗体、斜体、下划线、删除线，以及各文字框独立的精度回退。普通外观和 BMP 之间复用同一合成设备。

WIC bitmap target 只用于离屏预览。`LegacySkin::render_png` 的离屏入口同步使用共享的背景和文字布局代码；PNG 实时窗口仍由 issue 03 跟踪。

`windows-numerics = 0.3.1` 已存在于锁文件中，本次增加直接依赖以使用 Direct2D 绘制入口的坐标类型；同时启用既有 windows crate 的 WIC 功能。不增加图像处理框架或第三方解码器。

## 验证

2026-12-01：12 项绘制单元测试、25 项集成回归，共 37 项通过。

- GPU 纹理读回覆盖 96 / 144 / 192 DPI、四种文字对齐、精度回退、大小布局与字体样式；读数、DPI 和字体改变不会重复上传背景，也不分配离屏 CPU 帧。
- 两个 generation 相同但 GPU 设备不同的上下文不能共享位图；资源重建后能重新上传并恢复相同输出。
- 32 位 BMP 显式 Alpha 掩码测试确认 RGB 原值保持、输出 Alpha 为 255。
- 私有非输入桌面验证 BMP 遮罩、四档透明度、普通/BMP/PNG 切换、鼠标穿透、非法尺寸失败回滚和 DPI。
- 离屏 PNG 的源 Alpha、中心裁剪、逐项颜色和标签、个性化配置与精度回退兼容测试通过。
- `cargo check --all-targets --locked` 通过，保留上游 `disable_process_lookups_for_test` 未使用警告。`cargo clippy --lib` 沿用 issue 05 记录的兼容及上游既有警告抑制后通过，没有新增 lint 抑制。

测试继续使用固定 E: target 及 Cargo 默认增量设置；没有启动真实产品进程或修改用户设置、服务和网络。PNG 实时绘制及任务栏 GPU 呈现尚未迁移。
