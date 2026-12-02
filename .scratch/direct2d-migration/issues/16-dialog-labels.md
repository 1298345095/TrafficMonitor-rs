# 批量迁移原生对话框的普通标签

Status: resolved
Type: task

通过统一的原生标签初始化入口，把其他对话框中的普通 SS_LEFT STATIC 接入共享
DirectWrite/DirectComposition 画布。复用现有 windows crate、StatusLabel 和
StatusCanvas；不新增依赖。编辑框、列表、按钮、组合框等系统交互控件保留。

接管既有 HWND，保留直接父子关系、ID、文本、字体、布局基准和可访问名称。
普通标签保留原生颜色/背景刷及 accelerator prefix 的语义；图标、位图、边框、
自绘或其他特殊 STATIC 不自动接管。已有主监控画布复用，避免同一 HWND 重复
创建合成目标。自动创建的画布随父窗口结束；外部拥有的画布继续由其 owner 管理。

验证普通标签实际 GPU 字形、主题、字体、DPI、隐藏/更新/新建标签、原生消息和
生命周期。GDI 像素回归保留在未迁移的原生编辑框/按钮上，GPU 标签用纹理读回
验证。不启动真实产品、不修改日常用户数据或系统服务/网络，使用固定 E: target
和 Cargo 默认配置。

## 实现与验证

普通标签在共同的 install_children 流程结束后统一接管，无需逐个对话框替换 HWND。
显式单控件缓冲入口仍可用于原生编辑框/回归；已接管标签会移除原 GDI 缓冲子类。
画布 property 复用现有 typed owner；自动创建的画布将一个 Rc 转交父 HWND，在
WM_NCDESTROY 解绑、移除 property/子类并完成原生回调后释放。标签引用画布使用
Weak，原有 HWND 所有权仍归其父窗口；typed 画布提前释放时恢复接管控件的原生
样式和缓冲绘制，不销毁它们。

颜色从原有 WM_CTLCOLORSTATIC 契约读取文字色及实心/空心背景刷，临时 DC 保存/
恢复后释放，不读取帧、不测量或绘制 GDI 字形。不支持的刷型或特殊 STATIC 样式
不接管。原始文本继续由标准控件保存，DirectWrite 渲染副本处理 &/&&、快捷键
下划线与 SS_NOPREFIX；原生 SS_LEFT 使用整词换行并裁剪超宽单词。

共享画布原有下层目标在批量接管时换成上层目标，避免原生分组框整块遮住标签。
冻结场景扣除上层同级原生控件的矩形；标准分组框不作为整块遮挡。同组 GPU 标签
按真实 Z 序从低到高合成，空心背景刷保持透明。其他像素全部透明。单元测试直接
读回 GPU 纹理，验证覆盖原生编辑框的位置没有 GPU 像素，调整同级窗口 Z 序后
正确露出标签；实际桌面人工观察后由用户另行确认。

SDK 的四层 HWND 合成顺序和每层目标唯一性见
[CreateTargetForHwnd](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondesktopdevice-createtargetforhwnd)。
原生静态控件的前缀及换行契约见
[Static Control Styles](https://learn.microsoft.com/en-us/windows/win32/controls/static-control-styles)。

164 项不重复回归通过：桌面库 104 项、14 个集成测试目标共 60 项；1 项 WinUI
私有桌面 fixture 沿用原来的 ignored 标记。状态/画布定向测试共 12 项，覆盖
硬件/WARP 字形、前缀、96/120/144/168/192 DPI、主题/空心背景刷、禁用色、
同级遮挡、隐藏/重建、重复初始化、新标签接入及两种所有权的销毁/恢复。

完整 controller 的 18 类窗口审计逐个检查普通 STATIC 的 GPU 标记、原生字体、
编辑框边界与背景；打开和观察不修改设置文件。历史窗口原生集成测试同步更新了
旧的固定 B 字符串断言，符合此前已实现的自动单位：3072 B 显示 3.00 KiB，
原有记录、分页、累计和历史查询断言保留。原生编辑框/按钮已有像素保留测试继续
通过；GPU 标签不使用 HDC 像素读取作为字形验证。

Clippy 完成，新增/修改的标签适配与渲染代码无告警，其他模块既有告警保留。
全 workspace 所有目标编译通过，没有新增依赖或改变 Cargo/CRT 配置。

日志及后续冻结包根目录：`E:/RIIR/TrafficMonitor-rs-notes/dialog-labels-20261202/`。

## Answer

已在 codex/directwrite-dialog-labels 完成，冻结实现提交为
8914ea16e5b89e7591bf8442876e98c5782cabb9。两个产品共用 core Build ID
0.1.0-8914ea16e5b8-1796233457381。

正式包为 `package-8914ea1/TrafficMonitor-rs-0.1.0-8914ea16e5b8-1796233457381-windows-x64.zip`。
双产品 Cargo JSON 中的 core Build ID、EXE/PDB GUID+age、外置符号哈希、ZIP
清单及解压后的 52 个文件全部核验通过。两个 EXE 继续直接导入动态
VCRUNTIME140.dll，没有 gdiplus.dll 直接导入或静态 CRT 参数。

桌面 EXE 12,785,664 B，服务 EXE 1,616,384 B，ZIP 5,904,678 B。
ZIP SHA256：90BC739C35BCBD968E0AA74196DA3A9BD5151A7641E31731E4C90D2F5A32D542。
回执为 `package-8914ea1/receipt.json`，汇总为 `verification-summary.json`，
计数和源码审计为 `source-audit.json`，复核脚本为 `verify_package.py`，均位于上述
notes 目录。

2026-12-02 用户反馈“观察正常，继续”，本阶段真实桌面界面观察通过。
实施与自动验证未修改日常用户数据、系统服务或网络。
原生编辑框、特殊 STATIC/刷型、列表/按钮和字体/背景/输入区域兼容 API 仍保留。
收尾提交仅更新记录，不改变冻结包中的产品代码。
