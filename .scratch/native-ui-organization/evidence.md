# 原版风格界面整理证据

基线 bfb743e，分支 codex/organize-original-ui。此前4fe字体/背景观察窗口已关闭并
完成 Restore19；本轮实现与自动测试没有启动普通用户产品或安装服务。

## 原版参照与实现

只读检查原版 RC 的主窗口/任务栏菜单和 OptionsDlg.cpp；受用户要求，原版及
本轮截图均交给子代理查看。原版以三个选项页、组框、固定操作区和子菜单
区分监控、配置及低频功能。

Rust 主窗口从1120×1124逻辑像素的混排改为760×640的选项界面，包含主窗口、
任务栏窗口、常规和进程监控四页。11个显示顺序选择改为两列；GPU/磁盘移入
常规页；诊断信息退出日常页。保留命令ID、原有即时窗口操作和显示设置保存
所有者。页切换不读回或保存设置，公共底栏应用隐藏页的草稿。

原来的33个顶层菜单项改为13项（含分隔线），39个命令叶按用途分组。
语言、登录和双击动作进入常规页。原托盘/窗口可访问性恢复路径、勾选状态
及退出仍保留，新增子菜单沿用原生 RAII 错误清理。

复用现有 windows0.62.2，不引入新的GUI框架或依赖。没有修改原版仓库。

## 真实原生反馈

`native_options_pages_preserve_unsaved_values_and_short_menus` 驱动完整控制器，
在私有桌面验证四页显隐、750输入跨页保留、切页不写配置、显式应用写入750、
菜单可达/勾选及根菜单销毁后子菜单释放。

首轮图片检查发现第一页旧控件越界；增强后的原生坐标回归实际失败：144DPI
左边距72而预期48。调用者在窗口过程之外仍为unaware，MoveWindow再次虚拟化
已缩放的坐标。为Options创建/重排进入目标窗口DPI上下文后，回归通过。
重排同时更新原始逻辑坐标，保留既有分数DPI往返行为。上下文按作用域恢复。
Context7的本次检索未提供针对性内容，核对官方混合DPI说明：
https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications

外部目录 `E:/RIIR/TrafficMonitor-rs-notes/ui-organization-20261106/` 保存红绿日志、
red-options-page-0.bmp及修正后四页截图。子代理复看四页未见重叠或文字截断。
GPU/磁盘面向用户的说明简化为监控设备、使用率/活动时间及不可用原因，核心
计数与原详细诊断格式未变。变化/不变文字采样2204/2304次，缺字帧均为0。

## 回归与复核

不可变候选tree dccbe34421481a1086f9d6ce0d37c600d61fa53a相对bfb743e获得独立
Spec PASS0、Standards PASS0；此后生产代码未变。两处旧GPU诊断文案断言改成新
使用率文案后，三个字体/刷新回归通过；旧英文总标题断言改成四个新分组标题，
英文窗口测试通过。它们检查新可见行为，保留原未翻译字符及控件尺寸检查。

整套 `cargo test --all-targets --no-fail-fast` 执行103个目标，562通过、7忽略，
仅上述旧英文标题断言失败。修正后单目标1项通过，合并为563项通过/0未解决失败/
7忽略；原失败日志保留。没有为测试期望修改生产行为。严格生产Clippy通过；
变更夹具all/pedantic通过，保留既有未使用details测试helper的Rust警告。

源码、自动回归和私有桌面图片接受；固定ZIP普通用户菜单/分页观察仍待安排。
首版集成验收22的其他条件与23日常试用保持原状态。

## 固定观察包

编译源码569f86865a09d32f40a6e59d81bcb38b482c931e，tree
9c964b8065c8eb0987dad1992ab7286163131473，BuildID
0.1.0-569f86865a09-1793966380179。包目录
`E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-569f868-20261106-run01`。
ZIP35,337,882B/SHA39A79963A005721755658E6CBF42CEB5E1D04BEAB2832BD5D5A8C439790657B3；
receipt14F599BF363FB5BFEA587F508C420F8F2DDD6B099F1B111F02D62C42F5123294。
Main1B79DF4C838FC8DD1DAE4B2DADEE1D483BB4591DC2B78369F414F03E8FA07CF0；
service63A2A57D0E232D58F37B6788881779464F62402075FC9A638CC02CCB09E4B4AA。

现有pipeline一次完成，target49串行/incremental1/jobs2。根检查和独立产物
Spec/Standards均通过：编译器根包/两个内嵌BuildID、12文件在打包/ZIP/解压三处
一致、静态CRT、归档和实际PDB一致。Desktop GUID
CBD12982-E886-40C8-83A1-E2C83F4374D0/age1，service GUID
08B6B4E8-CEAA-4F9C-9BED-D78D9ABF8C0C/age1。43个包文件只读，未运行产品。

新UI-only工具包
`E:/RIIR/TrafficMonitor-rs-notes/ticket22-569f868-ui-operator-20261106-run01`，
manifest76C5F04D884B24A7446ACC8AEE4871546D76CBE6924F0E9D7AE47153B6AAA32F。
从已关闭4fe的A4DC清单复制133个authoring文件，只有pins/adapter/contract变更；
原UI-only dispatch/worker及ordinary备份/After/Restore19代码未变。AST、默认
入口无动作、服务/流量参数拒绝、12文件身份通过；133文件及manifest只读，
runtime目录为空。准备未查询native/profile/SCM，也未启动产品/UAC/流量。

待新的方便时段，仅切换四页、展开菜单、观察清晰度和布局后从托盘退出；
不应用设置、不安装/请求采集。原handle退出/默认日志/After核验后用原ordinary
actor恢复19设置。此前4fe窗口清理已结束，当前没有清理义务。

## 统一窗口刷新检查

569f868 的实际 UI-only 观察中，用户接受现有菜单，随后报告“网络详细信息”及
历史流量的“历史记录正常”仍闪烁。用户从托盘正常退出后，原 Restore 因保全
检查拒绝而未写入。只读比对发现 After 仅记录新增 skin-settings.json，当前仍与
After 一致；同时 display-settings.json 及两份历史已与 After 不同。用户说明只
打开显示设置、未更改选项，也未操作数据目录。未确定这些额外差异的来源。

本轮只清理已确认的临时 skin-settings.json：原基线不存在该文件，删除前保存
副本并核对 After 哈希，清理后显示设置及两份历史逐字节保持原样。收据保存于
外部 ui-organization-20261106/temporary-skin-cleanup.json；没有重跑被拒绝的
原 Restore，也没有以旧历史覆盖当前历史。

修复覆盖共用文字更新入口：系统字体初始化为原生文字 STATIC 和只读 EDIT
安装同一缓冲 subclass；自行管理主题字体的进程详情及排行设置显式接入。
WM_SETTEXT 先比较当前内容，变化时抑制原生同步绘制、再提交完整缓冲帧；
保留隐藏控件及外部暂停重绘状态。可编辑输入框、图标和自绘 STATIC 保留原行为。
补齐登录设置及排行设置缺失的系统背景画刷，并启用历史列表的原生双缓冲。
复用现有 windows 0.62.2 和已有缓冲绘制，未新增依赖。

新回归 system_dialog_setup_stabilizes_all_native_text_controls 在原生路径实际
失败：未变化文字100次更新仍传递100次 WM_SETTEXT（STATIC/只读 EDIT 均为100）；
修复后两者为0且没有无效区。变化更新、隐藏状态、重复初始化及可编辑输入框
行为同时验证。red-all-dialog-refresh02.log 和 green-dialog-inventory-and-pixels.log
保留红绿记录。

完整控制器回归逐一打开18个窗口，检查296个控件的轮廓字体、背景擦除以及
打开前后的19项设置字节；另覆盖四页布局和菜单可达。初次检查抓到排行设置
缺失背景。实时详情背景按其主题检查；关闭详情时保存窗口尺寸属现有语义。
18个窗口检查与既有真实像素时间采样、DPI及历史回归组成22项通过的首轮验证。
完整回归和正式打包结果随后记录；没有在用户桌面启动新产品、UAC或采集服务。

完整串行 `cargo test --all-targets --no-fail-fast -- --test-threads=1` 已完成：104目标、
565通过/0失败/7忽略。首次默认并行运行时，进程范围的菜单资源断言失败，多个
完整控制器私有桌面子进程停滞；检查进程CPU/日志无进展后终止整个测试树。
串行运行中这些用例全部通过。原并行日志未覆盖，结果以串行原生环境为准。
严格Clippy首次发现新代码一处u32到isize转换，已改为经过检查的转换。

### 字体来源统一

用户追问为什么详情和排行设置保留独立字体、原版是否如此。只读核对原版
TrafficMonitor/BaseDialog.cpp:312和338：普通对话框以语言默认字体/9pt为共同
规则，每个窗口按自身DPI创建字体并分配给控件；Common.cpp:1178提供统一分配。
原版皮肤主窗及任务栏另有用户外观字体。没有修改原版仓库。

Rust原先的三个普通窗口分别硬编码Segoe UI及13/14逻辑像素。增强的完整窗口
回归按窗口DPI对照独立的系统NONCLIENTMETRICS，实际抓到进程详情、排行设置和
任务栏外观设置的字体来源不一致（red-uniform-dialog-fonts.log）。现将公共
native_ui_font里的系统消息字体工厂复用于这三个窗口，保留原有主题、DPI及
资源释放所有者；皮肤、任务栏监控区、排行自绘区的外观字体保持原语义。
Rust采用系统消息字体，借鉴原版“普通对话框统一规则、按窗口DPI创建”的结构，
没有将原版语言字体规则声称为系统字体规则。字体调整后的原生回归随后记录。

字体统一后的16个原生目标44项全部通过，覆盖完整窗口/三种DPI路径、真实文字
像素采样、详情及连接、排行、任务栏外观、英文控件、归属地、签名/进程动作、
GPU/磁盘设置及历史。当前18窗口/296控件的字体来源、背景及打开行为检查通过。
日志为green-uniform-fonts-and-native-ui.log。后续两处格式/经过检查的标志转换及
测试指针写法修正后，history_window和native_dialog_refresh两项再次通过。

生产 `cargo clippy --lib --bins -- -D warnings` 通过；变更夹具与生产的
all/pedantic也通过，只有既有disable_process_lookups_for_test未使用的Rust警告。
fmt及diff检查通过。正式ZIP后续记录；实际用户桌面的集中观察仍待安排。

## 2026-11-30 当前目录集成

当前E:/RIIR/TrafficMonitor-rs停留于6852963，先前界面整理尚在独立工作树中。
本轮从该基线建立codex/organize-ui，接入f99fa5b、ad62adf、67557e0、3ecd9f3、
4fe350a、569f868及40661b6的界面相关改动；未接入ETW与图标缓存的其他功能提交。
仅文档追加处发生合并冲突，历史记录保留；当前采集代码与依赖清单无差异。

当前目录的7个原生目标27项通过。18窗口的字体/背景/打开行为与四页设置/完整菜单
均通过。按用户偏好由子代理查看四张私有桌面截图：未发现文字截断、控件重叠、
按钮越界或底栏遮挡；进程页比任务栏设置留白更多。截图为采样中状态，变化文字
另由实际像素回归覆盖。本轮未在用户桌面启动产品或改变用户设置。

完整串行104目标最初553通过、2失败、7忽略，失败是旧夹具的固定14像素字号与
720DIP必定换行假设。DPI夹具改用独立系统NONCLIENTMETRICS查询，同时核对高度、
字重和字体名称；状态夹具在640DIP使用服务/采集三段说明，实际测得窄窗所需96像素、
宽窗72像素，验证增高、控件下移、恢复宽窗及短状态后复原。两目标各1通过，
合并555通过/0未解决失败/7忽略；未为期望值修改生产行为。原失败日志保留。

严格生产Clippy及变更夹具all/pedantic通过，只有原有未使用helper的Rust警告。
增量编译=1/jobs=2，串行复用E:上的target49；日志及截图保存于
`E:/RIIR/TrafficMonitor-rs-notes/ui-workspace-integration-20261130/`。
旧段落中的源提交、普通桌面观察及恢复收据均为原分支历史；当前包另行记录。

### 当前目录交付包

源码b5de72095ec8ed314d07d758fd090d27d995f481，BuildID
0.1.0-b5de72095ec8-1796107658701。tools/package.ps1在incremental=1/jobs=2下
完成静态CRT Release构建，保留target49缓存。包目录为
`E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-b5de720-20261130-ui/`。
ZIP35,314,777字节，SHA256
7356D0081FB8FD1AECA9B1EFF0FC251B22A268A4013313316F1D80A4DC9B787E。
编译器BuildID、静态导入及EXE/PDB符号检查通过，清洁解压12文件与清单一致。
没有启动产品程序或触发UAC，当前源码目录在打包完成时干净。
