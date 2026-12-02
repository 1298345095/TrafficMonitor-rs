# Direct2D Clear 与 DirectComposition Surface 契约核验

核验日期：2026-12-01。范围：公开官方契约、MicrosoftDocs 原文、微软示例与相关 GitHub Issues。研究代理完成资料核验，未编译或启动 UI；下述最终归因、编译器证据和实屏实验由主执行代理补入。按 research 技能进行，先 resolve Context7，再查询 DirectComposition 文档；Context7 对精确 API 的覆盖不足，随后直接核验 Microsoft Learn 与官方源码。

## 结论

**公开契约支持在 DirectComposition 更新目标上用 Clear 初始化像素；没有查到“不透明背景必须用 FillRectangle”这一限制。** `BeginDraw` 文档明确把先清除 render target 列为覆盖更新矩形每个像素的合法方式；`Clear` 文档允许指定颜色，按 straight alpha 解释，并受活动 axis clip 限制。因此，不能仅凭本项目改用 FillRectangle 后正常，就断言 Clear 违反 API 契约或认定 Windows 有已知 bug。[BeginDraw 契约](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)、[Clear 契约](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-clear%28constd2d1_color_f%29)

**根因已定位到旧调用方的悬垂颜色指针。** 旧代码的 `Some(&colorref(...))` 位于 `if/else` 分支尾部，隐式转换为裸指针后返回；颜色临时值在分支结束时已结束生命周期，Clear 随后读取该指针。优化后的最小 LLVM IR 把颜色初始化整个删除，只保留栈地址和 FFI 调用。绑定拥有颜色值的局部变量后，直接 Clear 的完整任务栏程序已通过黑、白、透明实屏复核，不再需要额外背景矩形。证据见本文末尾。

没有一手证据支持“Clear 被转成背景元数据后丢失”“Clear 不计入 dirty/coverage”“跨进程 child 禁止 opaque Clear”等说法；现有最小程序和调用方生命周期修正也无需引入这些假设。这里不将调用方未定义行为归因于 DWM 或驱动缺陷。[公开合成模型](https://learn.microsoft.com/en-us/windows/win32/directcomp/bitmap-surfaces)、[Rust 引用到裸指针 coercion](https://doc.rust-lang.org/reference/type-coercions.html#coercion-types)、[Rust 临时作用域](https://doc.rust-lang.org/reference/destructors.html#temporary-scopes)

## 输入事实与本研究边界

以下来自主执行代理提供的本项目实测记录，未由研究代理独立复测：原任务栏宿主下，不透明黑/白/灰 Clear 的背景没有出现在最终屏幕，文字可见；测试构建 EndDraw 前、PopClip 后的纹理 readback 曾包含 alpha=255 的清除色；增加 Flush、移除 WS_EX_TRANSPARENT 并 FRAMECHANGED 均无效；显式 FillRectangle 后屏幕正确，首轮 `Clear(None)` 加 FillRectangle 的规避实现已通过用户开关往返确认。旧调用方存在未定义行为，不能将这些观测视为传入有效颜色时 Direct2D 的行为承诺。

初版黑色取样没有独立校准宿主底色，可能把原本黑色误判为 Clear 生效，**不能把初版 minimal-screen-01 报告视为 Clear 成功的证据**。主执行代理随后完成校准后的 96 DPI、192×96 最小场景：自有 top-level 和同进程 child，各在同一 Surface 连续切换黑、白、RGB(51,102,204)，分别比较 Clear 与 Fill 两条路径，共 12 项。研究代理已直接读取报告，12 项 `background_matches=true` 且 `red_marker=true`。这证明这些已校准配置能够正常显示不透明 Clear，排除“该 adapter 上 Clear 普遍失效”的说法；当时原任务栏差异尚未解释，后续才发现临时颜色的生命周期差异。[校准实测报告](E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-20261201/minimal-screen-02.json)

## Clear、transform 与 clip

| 核验项 | 证据类型与结论 |
| --- | --- |
| Clear 的颜色与作用域 | **规范**：NULL 为透明黑；非 NULL 颜色按 straight alpha 解释；活动 `PushAxisAlignedClip` 限制其作用区域。没有“不透明 Clear 仅清理缓存、不会成为画面内容”的例外。[Clear](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-clear%28constd2d1_color_f%29) |
| clip 与 transform | **规范**：clipRect 单位是 DIP，在 Push 时由当前 world transform 转换，再取 axis-aligned bounding box。当前实现先设置 offset 平移，再 Push 本地矩形，方向与此契约一致。[PushAxisAlignedClip](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-pushaxisalignedclip%28constd2d1_rect_f_d2d1_antialias_mode%29) |
| “Clear 忽略 transform” | **证据边界**：已核验的 Clear API 页及其 MicrosoftDocs 原文没有直接写这句话。可靠表述是 Clear 清除绘制区域并受已建立的 clip 限制；不要把平移矩阵本身当作 Clear 的矩形参数。clip 经 transform 建立后限制 Clear，是上述两份规范共同支持的推论。[Clear 原文](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/d2d1/nf-d2d1-id2d1rendertarget-clear%28constd2d1_color_f%29.md)、[Push 契约](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-pushaxisalignedclip%28constd2d1_rect_f_d2d1_antialias_mode%29) |
| Pop 的意义 | **规范**：每次 Push 必须配对 Pop；Pop 后只是不再限制后续绘制。Push 文档另说明 clip 边缘的混合在 Pop 时完成，漏 Pop 可能产生边缘伪影。不能将 Pop 理解成“撤销内部 Clear”。当前 readback 已在 Pop 后进行，因此“只是在 Pop 前看到了临时结果”与输入记录不符。[PopAxisAlignedClip](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-popaxisalignedclip)、[PushAxisAlignedClip](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-pushaxisalignedclip%28constd2d1_rect_f_d2d1_antialias_mode%29) |

在 `r = dpi / 96`、DIP 坐标成立时，平移 `offset/r` 后 Push `(0,0,width/r,height/r)`，数学上对应更新纹理的像素矩形 `[offset.x, offset.y, offset.x+width, offset.y+height]`。这是坐标核算，不是对运行时实际 DPI/offset/clip 的测量。微软相同 DComp 路径示例也先 SetDpi，再以 `offset * 96 / dpi` 设置平移。[微软 2014 年 DirectComposition 示例](https://learn.microsoft.com/en-us/archive/msdn-magazine/2014/july/windows-with-c-embracing-the-windows-composition-engine)

## BeginDraw、初始内容与提交边界

**规范**：`BeginDraw(None)` 更新整个逻辑位图；返回 offset 仍可非零，返回对象可能每次不同，不能缓存。该对象不是带有上一帧内容的持久 framebuffer，更新区域初始内容未定义，必须覆盖其中每个像素。[BeginDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)

**规范**：传入 ID2D1Device 的 `DCompositionCreateDevice2` 允许 Surface 的 BeginDraw 返回同一 D2D device 的 ID2D1DeviceContext，并已选好目标。对此返回的 context 不应调用自己的 BeginDraw/EndDraw；应在绘制后尽快释放，再用 Surface 生命周期结束更新。现有摘要的 `PopClip → drop context → surface.EndDraw → composition.Commit` 没有表现出这方面的契约违规。[DCompositionCreateDevice2](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-dcompositioncreatedevice2)、[BeginDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)

**规范与已知限制**：EndDraw 完成更新；在 EndDraw 之前调用 Commit 不会提交该更新。EndDraw 后再 Commit 才使更新进入屏幕合成。`Flush` 只执行待处理的 Direct2D 命令，文档还明确它不 flush 关联的 Direct3D context，因此它不是 EndDraw/Commit 的替代物。[EndDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-enddraw)、[Commit](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice2-commit)、[Flush](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-flush)

**推断**：EndDraw 前 readback 得到 opaque clear，能证明被复制的更新目标当时具有这些像素，不能单独证明最终呈现内容、可见区域及合成状态相同。官方更新/提交边界解释了为什么仍需实际屏幕验证；它没有证明是哪一个后续环节出错。[EndDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-enddraw)、[Composition surface](https://learn.microsoft.com/en-us/windows/win32/directcomp/composition-surface)

## 微软示例能证明什么

- **同路径示例，清除透明色**：微软 2014 年示例使用 `DCompositionCreateDevice2(d2d)`、B8G8R8A8 PREMULTIPLIED Surface、`BeginDraw<ID2D1DeviceContext>`、SetDpi 与 offset 平移，然后 `Clear()`、绘制、Surface.EndDraw、Commit。它支持此生命周期和用 Clear 初始化的做法，但其 Clear 不是 opaque color；不能称为“不透明 Clear 的直接演示”。[示例原文](https://learn.microsoft.com/en-us/archive/msdn-magazine/2014/july/windows-with-c-embracing-the-windows-composition-engine)
- **其他 Composition API，透明 Clear**：Microsoft.UI.Composition native interop 示例也取得 D2D context 后 Clear 透明黑并画文字。它使用 `ICompositionDrawingSurfaceInterop`，不是本项目的 `IDCompositionSurface`，只能作为旁证。[Composition native interoperation](https://learn.microsoft.com/en-us/windows/apps/develop/composition/composition-native-interop)
- **不透明矩形示例，FillRectangle**：微软经典 DirectCompositionEffects 的 `CreateSurface`（源文件约 325–403 行）用 IGNORE alpha、`BeginDraw<IDXGISurface>`，再由自行创建的 D2D context FillRectangle 覆盖 offset 矩形。它说明显式矩形填充是正常用法，但没有注释说 Clear 不受支持；alpha 模式及 context 获取方式都不同。[Application.cpp](https://github.com/microsoft/Windows-classic-samples/blob/main/Samples/DirectCompositionEffects/cpp/Application.cpp#L325)

本轮未找到完全同路径、显式 opaque Clear 且展示最终屏幕结果的微软示例。这是检索结果，不是 API 禁止的证据；opaque Clear 合法性的依据仍是 API 颜色语义及 Surface 更新契约。[Clear](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1rendertarget-clear%28constd2d1_color_f%29)、[BeginDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)

## 窗口与跨进程父窗口边界

**规范**：CreateTargetForHwnd 允许 top-level 或 child；传入的 hwnd 本身必须属于调用进程，文档没有要求其 parent 同进程。`topmost=true` 是相对该 hwnd 的子窗口层级；所有层仍受该窗口 visible region 裁剪。因此它不是绕过父窗口/可见区域的全局置顶开关。[CreateTargetForHwnd](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondesktopdevice-createtargetforhwnd)

**已知限制**：SetParent 文档说明，不同 DPI awareness 模式的跨进程 parenting 会强制 reset 子窗口进程的 DPI awareness。这使 parenting 前后 awareness、有效 DPI 与真实像素尺寸成为有官方依据的控制变量；文档没有将该行为与 Clear/FillRectangle 差异联系起来，故不能据此认定本案根因。[SetParent](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setparent)

## 已知问题检索与未证假设

检索 GitHub Issues（含 `IDCompositionSurface Clear`、`DirectComposition Clear opaque/dirty/coverage` 及微软样例仓库），没有找到微软确认与本案一致的已知问题。API 搜索的精确 `IDCompositionSurface Clear is:issue` 结果仅命中下列 SurfaceImageSource 报告；搜索不是穷举性不存在证明。

| 一手问题记录 | 为什么不能作为本案根因 |
| --- | --- |
| [microsoft-ui-xaml #9800](https://github.com/microsoft/microsoft-ui-xaml/issues/9800) | 报告 SurfaceImageSource 的返回纹理尺寸和边距变化，涉及 ScrollViewer；不是 IDCompositionSurface opaque Clear 在最终 DWM 画面消失的复现，也没有微软确认的同因结论。 |
| [Windows-classic-samples #85](https://github.com/microsoft/Windows-classic-samples/issues/85) | 报告 LayeredChildWindow 样例的控制子窗口不可见；问题正文没有 Clear/Fill 对照或更新纹理证据。不能据此认定 Clear 缺陷。 |

“Clear 背景元数据丢失”“dirty/coverage 跟踪遗漏”“跨进程 child 特例”目前都是**未证假设**。公开契约仍要求更新矩形完整初始化并提交，而不是仅提交发生了几何绘制的像素；没有查到将 Clear 从更新中排除的例外。[BeginDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-begindraw)、[EndDraw](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositionsurface-enddraw)

## Rust 临时颜色与 FFI 裸指针：根因

主执行代理提供的旧代码形状如下；windows-rs 0.62.2 的具体签名信息来自主执行代理，本研究代理没有修改或编译它：

```rust
target.Clear(if transparent {
    None
} else {
    Some(&colorref(palette.background))
});
// Clear 的参数类型：Option<*const D2D1_COLOR_F>
```

**规范一：隐式转换能在这里发生。** Rust Reference 明确允许 `&T` 转成 `*const T`。函数实参、enum variant 字段都是 coercion site；已知结果类型的 block 会把 coercion 传播到尾表达式，包括 if/else 的 block。故这里不能因源码写了 `&colorref(...)`，就推定返回的是携带借用生命周期的 `Option<&D2D1_COLOR_F>`；目标类型要求它成为 `Option<*const D2D1_COLOR_F>`。[Type coercions](https://doc.rust-lang.org/reference/type-coercions.html#coercion-sites)

**规范二：临时值有比外层调用语句更短的作用域。** Reference 的 temporary-scopes 规则包含 if body 和 else block；Rust 2024 还增加 block 尾表达式完成后立即销毁其中临时值的规则。Edition Guide 以 `let x = { &String::from("1234") }.len();` 说明：2024 中 String 在 block 结束时销毁，早于外侧 `.len()`，安全引用会因此被编译器拒绝。[Temporary scopes](https://doc.rust-lang.org/reference/destructors.html#temporary-scopes)、[2024 tail expression temporary scope](https://doc.rust-lang.org/edition-guide/rust-2024/temporary-tail-expr-scope.html#temporary-scope-may-be-narrowed)

**规范三：不能把临时生命周期延长视为自动补救。** Reference 的 temporary lifetime extension 基于特定语法，主要描述 let initializer 等情形；本案是向 Clear 传递 if 表达式，不能从“参数里出现 `&`”推出颜色会保持到外层语句结束。运行时 `palette.background` 转换结果也不应未经核验就当作被提升到静态存储的常量。[Temporary lifetime extension](https://doc.rust-lang.org/reference/destructors.html#temporary-lifetime-extension)、[Constant promotion](https://doc.rust-lang.org/reference/destructors.html#constant-promotion)

**对精确代码形状的推导**：对运行时产生、未被常量提升的颜色临时值，else 尾表达式构造 Some 时取得其地址；该分支结束后，外层得到的是裸指针，颜色临时值的作用域已经结束，随后才进入 Clear 调用。若 FFI 读取此指针，不能满足“底层 allocation 仍存活”的必要条件。标准库指出，引用转换得到的指针仅在底层 allocation 仍存活等条件下具有读写有效性；每个栈变量都视为独立 allocation。指针地址看似仍在栈内、字节偶尔未被覆盖，均不能替代存活条件。[std::ptr 安全契约](https://doc.rust-lang.org/std/ptr/index.html#safety)

**edition 的限定**：这不是 2024 特有回归。if body/else block 本身已列为临时作用域；2024 新增的是 block tail 的更广泛收窄。主执行代理已用不解引用指针的 Drop 顺序 witness 对比 2021 与 2024，两者均在进入 API 之前销毁分支临时值。带 Drop 的 witness 单独只能证明顺序；原始无 Drop 颜色的初始化缺失另由下面的编译器 IR 与实屏对照佐证。[Reference 作用域规则](https://doc.rust-lang.org/reference/destructors.html#temporary-scopes)、[Edition Guide](https://doc.rust-lang.org/edition-guide/rust-2024/temporary-tail-expr-scope.html)

**具有可解释性的对照**：将颜色先绑定在调用所在的外层 block，再传指向该 local 的指针，使颜色 local 的作用域覆盖整个 Clear 调用。Reference 规定 let local 的作用域是包含该 let 的 block；最终实现的 owned Option 同样满足这个条件。主执行代理已完成同配置实屏对照，结果见下节。[Local variable scopes](https://doc.rust-lang.org/reference/destructors.html#scopes-of-local-variables)

## 最终实验证据与修正

所有实验文件在 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-20261201/`；只使用自有测试窗口或独立数据入口，未修改日常数据、服务或网络。

1. **生命周期顺序**：`temporary_scope_witness.rs` 不解引用任何指针，仅在带 Drop 的值上记录销毁/调用顺序。Rust 2021 与 2024 均得到 `branch temporary: ["color dropped", "API entered"]`；命名局部变量得到 `["API entered", "color dropped"]`。这不是 2024 特有回归。
2. **原始无 Drop 颜色结构的编译器证据**：`clear_argument_ir.rs` 使用与 windows-rs 相同的 `Option<*const Color>` 绑定形状，外部 FFI 仅声明、不执行。`rustc 1.100.0 --edition=2024 --crate-type lib --emit=llvm-ir -O -C panic=abort` 的 `clear_argument_ir.ll` 显示旧 `old_call` 只有分配 16 字节栈空间、选择地址、调用 FFI；没有调用 colorref，也没有初始化 RGBA。`owned_call` 保留颜色构造与写入，且 `lifetime.end` 在 FFI 调用之后。这解释了 Release 为什么可能读到零 Alpha/无效颜色；不能依赖未定义行为在所有构建中表现一致。
3. **分离平台与调用方**：最小程序使用命名颜色值，黑/白/非中性色在 own top-level、同进程 child、96/144/192 DPI、192×96 和 302×60 等已记录配置正常。原型源码已归档为 `composition_clear_probe.rs`，不留在默认项目构建中。
4. **同一生产路径的实屏对照**：只将背景改为拥有值的 local，去掉额外 FillRectangle，保留原 Surface/clip/EndDraw/Commit/窗口样式。`owned-clear/source.patch` 与 manifest 保存代码差异和二进制哈希。`owned-clear-black-01`、`owned-clear-white-01`、`owned-clear-transparent-01` 各 596/596 像素符合预期；采用仓库 `tests/taskbar-background.ps1` 校验。未增加 Flush、父重绘或诊断环境开关。

正式修正：

```rust
let background = (preview || !palette.is_background_transparent())
    .then(|| colorref(palette.background));
unsafe {
    target.Clear(background.as_ref().map(std::ptr::from_ref));
}
```

`Option` 拥有颜色值，临时借用及其裸指针只在本次调用中使用；颜色的生命周期覆盖 Clear。首轮 FillRectangle 恢复了功能，但绕开了错误表达式；最终修复不再保留该规避绘制。

修正代码提交为 `8b268fe`。84 项原生/Debug 相关测试和 6 项 Release 绘制测试均通过，库 Clippy 与全目标编译通过。正式框架依赖包的 52 个文件校验通过，回执位于 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-clear-lifetime-8b268fe-20261201/receipt.json`。
