# 迁移原生 Top 5 排行窗口正文

Status: resolved
Type: task

继续用户授权的渐进迁移。将旧原生 Top 5 窗口的背景、文字、速率测量和图标绘制
迁至现有 Direct2D/DirectWrite + D3D11/DirectComposition Surface 后端。保留
窗口大小、两组五行、文本省略、主题、DPI、悬停/固定/关闭/右键及设置行为。

底部 BUTTON/复选框仍为原生控件，保留其字体和 CTLCOLOR 适配。合成树放在子 HWND
下方，并在 HWND 销毁前解除绑定。复用 windows/WIC，图标保留预乘 Alpha；GPU
位图按 Surface generation 失效，缓存只保留当前榜单使用的进程图标。

验证硬件/WARP 像素读回、两组五行、长名称省略和速率列、主题及 DPI、图标缓存与
重建设备；复用私有非输入桌面交互和主题回归。原 GDI GetPixel 的主题断言改为
成功提交回执，实际颜色另由 GPU 像素测试验证，不将 HDC 当作合成输出截图。
不启动真实产品、服务或 UAC，不改用户数据。沿用 Cargo 默认增量与固定 E: target。

## 实现与回归

desktop 库中的 `native_ranking` 拥有 DirectWrite 字体、WIC 工厂、GPU 图标纹理和
共享 Surface。回退窗口只负责冻结 Scene 和驱动呈现；正文的 DrawTextW、
GetTextExtentPoint32W、DrawIconEx、内存 DC/Bitmap 与 BitBlt 已删除。原生控件仍
保留 HFONT、HBRUSH 和 CTLCOLOR。首帧在显示前提交，合成绑定在 HWND 销毁前解除。

共享 Surface 新增 Layer 选项，既有调用继续为 AboveChildren，排行使用
BelowChildren。尝试为排行禁用系统重定向后，私有桌面的原生子控件像素无法读取；
为混合窗口保留系统重定向后，原有子控件字形保留回归通过。因此排行不使用
WS_EX_NOREDIRECTIONBITMAP；应用侧没有恢复 GDI 正文或 CPU 帧复制。

95 项不重复测试通过：原桌面库 81 项，另增加第 3 项排行 GPU 回归；原生排行
窗口 1 项、共享主题 3 项、悬停/固定交互 8 项、原生提示 1 项。三项排行 GPU
测试包括硬件/WARP 两组五行的文字和图标、96/144/192 DPI、明暗主题、长名称裁剪、
速率列、纹理复用、解除绑定后的重建、离榜释放和单个图标不可用时保留文字。
设备重建是主动解除绑定后重建，不代表实际重置过显卡驱动。

HDC GetPixel 不再读取排行 GPU 正文；相关主题断言改为成功提交的调色板回执，
实际颜色、文字、图标和覆盖范围由 GPU 纹理读回验证。原生子控件的像素保留断言
继续使用原方法，未弱化为重新绘制的截图。全 workspace 所有目标编译通过；
Clippy 命令完成，修改的生产绘制模块没有告警，仓库其他既有告警保留。

日志和后续冻结包目录：`E:/RIIR/TrafficMonitor-rs-notes/native-ranking-20261202/`。

## Answer

已在 codex/direct2d-native-ranking 完成，冻结源提交为
e8bfc7240984f9e1edd0631bf06b69b2e8214e8f。Build ID 为
0.1.0-e8bfc7240984-1796222931398，两个产品构建均从 core 提供同一身份。
EXE/PDB GUID+age、外置符号和解压后 52 文件清单/哈希校验通过。

桌面 EXE 12,704,256 B、服务 EXE 1,616,384 B、ZIP 5,877,123 B；两个产品仍使用
动态 VCRUNTIME140.dll，导入表无 gdiplus.dll。没有启动真实产品做人工界面观察。

正式包回执：`package-e8bfc72/receipt.json`；汇总：`verification-summary.json`；
源代码检查：`source-audit.json`，均位于上述 notes 目录。ZIP SHA256：
EAAE638955A62CBAEDA6894F61B3253CDF16A36186F4B01FC91BE3A800870A04。
收尾提交只更新验收记录，不改变冻结产品代码。

参考：[合成层与子 HWND 的顺序](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-createtargetforhwnd)、
[WIC 预乘格式与 Direct2D](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicformatconverter-initialize)。
