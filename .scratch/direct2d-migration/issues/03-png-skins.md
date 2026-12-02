# PNG 皮肤迁移

Status: resolved
Type: task
Blocked by: 02

迁移 GDI+ 图片与文字绘制，保留原图内容、布局和中心裁剪规则。实时输出改用预乘 BGRA 的 `IDCompositionSurface`，WIC bitmap target 只承担离屏预览。先处理 PNG 透明区域的命中兼容，再切换实时后端。验证半透明边缘、文字抗锯齿、整窗透明度、DPI、精度回退和 PNG/BMP/普通外观切换。

## Answer

PNG 实时画面已通过 `IDCompositionSurface` 直接由 Direct2D / DirectWrite 绘制。普通、BMP、PNG 外观复用同一 GPU 提交与设备恢复路径；背景保持预乘 BGRA、原布局和整数中心裁剪规则。WIC 负责解码与离屏预览，皮肤资源验证也统一改用 WIC，保留损坏 PNG 回退 BMP 及失败资源路径提示。

透明命中由缓存的背景 Alpha 与 DirectWrite 字形覆盖合并成 Win32 region，不分配整帧 CPU 色彩图，也不在实时路径读取 GPU 纹理。背景按与 GPU 相同的裁剪几何进行双线性采样；文字复用绘制时的布局算法，保留四种对齐、字体样式和超宽速率的精度回退。Direct2D 字形缓存与 DirectWrite 分析在边缘及半像素基线舍入处可能相差一个物理像素，因此字形及装饰的命中覆盖保守增加一像素边缘，避免 region 裁掉可见笔画；透明间隙仍可穿透。

可选 BMP 遮罩仍与 PNG Alpha/文字覆盖取交集。完全透明的 PNG 使用空 region，不套用 BMP 空遮罩的矩形回退。覆盖未变化时不重复设置窗口 region。整窗透明度与鼠标穿透继续沿用既有合成/Win32 输入策略。

删除旧 `PngRenderer`、GDI+ 皮肤解码及 DIB/`UpdateLayeredWindow` 实时路径，保留 `RenderedSkin` 离屏预览接口。其他模块仍使用 GDI+，对应 Cargo feature 保留。新增直接依赖 `windows-core = 0.62.2`，供既有 windows-rs 的 `implement` 宏生成 DirectWrite COM 回调；版本原已存在于锁文件，没有另加图像或渲染框架。

## 验证

2026-12-01：16 项绘制/皮肤单元测试与 26 项集成回归，共 42 项通过。

- GPU 纹理读回验证 PNG 预乘 Alpha、中心裁剪、大小布局、96 / 120 / 144 / 192 DPI、四种对齐、粗斜体/下划线/删除线及中英混排。可见像素均被命中覆盖包含；实时绘制不创建离屏 CPU 色彩帧。
- 显式使用硬件及 WARP 设备绘制 PNG，验证 96 / 144 / 192 DPI、半透明源像素、命中覆盖和合成透明度提交。既有纹理缓存、设备丢失故障注入和重建测试通过。
- 私有非输入桌面验证全透明 PNG、透明背景上的文字、遮罩交集、整窗鼠标穿透开关、透明度和 PNG/BMP/普通外观切换；没有操作真实鼠标或输入桌面上的可见窗口。
- 皮肤个性化、原格式兼容、PNG 损坏回退和资源路径、离屏 Alpha/裁剪、逐项颜色标签与精度回退回归通过。
- `cargo check --all-targets --locked` 通过，保留上游 `disable_process_lookups_for_test` 未使用警告。`cargo clippy --lib` 沿用 issue 05 的既有警告抑制后通过；新增两项局部抑制仅针对 windows-rs COM 宏生成的 `inline(always)` 与指针转换。`cargo fmt --all --check` 通过。

构建继续复用固定 E: target 和 Cargo 默认增量配置。下一阶段为 issue 04 的任务栏迁移。
