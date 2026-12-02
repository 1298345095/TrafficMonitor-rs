# 迁移原生进程详情的父窗口背景

Status: resolved
Type: task

将实时进程详情父窗口的 FillRect 背景绘制迁至共享 D3D11/DXGI/
DirectComposition Surface 后端的 below-children 层。复用 windows 与 Surface，
不新增依赖；原生列表、按钮、编辑框和其主题刷/字体继续由系统管理。

保持明暗/系统主题及主题资源失败的可读配色，首次显示前提交背景，尺寸/DPI
变化更新画面，稳定采样不重复提交。隐藏窗口延迟 GPU 初始化，设备失效重建；
在 HWND 销毁前解除绑定。保留同一 HWND 的上层标签画布与各子窗口的合成表面。

用硬件/WARP GPU 纹理读回验证背景颜色、Alpha、尺寸、DPI 和重建；私有非输入
桌面验证实际详情窗口的生命周期、子控件绘制、选择复制、主题和布局。旧 HDC
断言不冒充 GPU 背景像素；原生子控件的像素回归继续保留。沿用固定 E: target、
默认 Cargo 和动态 CRT，不启动日常实例或修改日常数据/系统服务/网络。

## 实现与验证

新增 `native_background::Renderer` 作为既有 Surface 的薄适配器：只冻结物理
尺寸、DPI 和背景色，使用 below-children 目标执行完整不透明 Clear。保留上一
成功帧；相同输入且设备有效时不提交，零尺寸不丢弃原帧，显式 detach 清除绑定。
没有新建图形后端或依赖，也没有修改 Cargo profile、CRT 或采样/历史数据逻辑。

进程详情的稳定 State 持有该 renderer。隐藏创建不分配其 GPU 目标；show 的
刷新入口在显示 HWND 前提交背景。主题应用、WM_SIZE、WM_PAINT/WM_ERASEBKGND
和采样刷新协调实际尺寸/颜色和设备有效性。正常绘制只验证更新区域，不再向
传入 HDC 进行 FillRect；GPU 失败时交回窗口类原有的系统背景处理。
WM_NCDESTROY 在清除状态指针前解除背景绑定。父窗口保留系统重定向；列表、
编辑框、按钮、字体和主题刷仍按原有协议工作，上层标签合成目标不被占用。

硬件/WARP 纹理读回测试覆盖 96/120/144/168/192 DPI、黑白/明暗/彩色背景、
全帧不透明 Alpha、改变/缩小尺寸、空尺寸、稳定输入复用、detach/重建，以及
同 HWND 上下两个目标共存和单独释放。实际详情窗口的私有桌面 fixture 记录
成功提交，验证首次 show 前已提交、隐藏创建未提交、稳定采样不提交、主题设置
返回前已更新，以及主题刷分配失败时仍以相同系统色绘制。

156 项不重复回归通过：桌面库 108 项，controller/退出 37 项，详情动作/连接/
DPI/刷新/状态各 1 项，详情窗口 3 项，共享主题 3 项；1 项既有 WinUI fixture
沿用 ignored。原有原生子控件像素保留、连接按钮移动后的无残留和选择/布局
回归均通过。初次 18 类窗口审计仍要求 GPU 父背景向 HDC 填色，该断言调整为
不得修改调用方 HDC 后，18 类/298 控件的同一精确审计通过；修改仅在测试中，
之前通过的产品测试证据继续有效。GPU 背景本身使用纹理读回核验。

Clippy 完成，新增生产模块无告警，其他模块既有告警保留。全 workspace 所有
目标编译通过。日志和可复核脚本位于
`E:/RIIR/TrafficMonitor-rs-notes/details-background-20261202/`：
`regression-initial.log` 保留初次结果，`dialog-audit.log` 记录精确审计重试，
`details-regression.log` 记录其余详情测试，`check.log`、`clippy.log` 与
`source-audit.json` 记录编译和源码边界。

未启动真实产品进行人工观察，未修改日常用户数据、系统服务、网络或 TUN。

## Answer

已在 `codex/direct2d-details-background` 完成，冻结实现提交为
`db505a2b9eb17974acfb7f38aa0b7b29dbcb21fc`。正式包为
`package-db505a2/TrafficMonitor-rs-0.1.0-db505a2b9eb1-1796235438180-windows-x64.zip`，
两个产品共用 core Build ID `0.1.0-db505a2b9eb1-1796235438180`。

52 文件的 ZIP/解压清单与哈希、两个 Cargo JSON 中的 core Build ID 来源、
EXE/PDB GUID+age 和外置符号哈希核验通过；两个产品继续直接导入动态
VCRUNTIME140.dll，没有 gdiplus.dll 直接导入或静态 CRT 参数。桌面 EXE
12,794,368 B，服务 EXE 1,616,384 B，ZIP 5,913,958 B。
ZIP SHA256：747F1C1BF1D02B3D8B8C5B84C36EDEE730CE82735BBDC2957163E70A40FC0391。

回执位于 `package-db505a2/receipt.json`；notes 根目录保留
`verification-summary.json`、`source-audit.json`、`verify-development.sh`、
`verify-remaining.sh` 与 `verify_package.py`。本阶段完成自动验证与打包，
未启动真实产品做人工观察。原生 EDIT/特殊 STATIC 缓冲、系统控件及字体/主题刷/
输入区域的兼容 API 仍保留。收尾提交仅更新记录，不改变冻结包的产品代码。
