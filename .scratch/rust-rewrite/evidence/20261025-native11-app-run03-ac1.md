# 34：run03基础实机通过，仅完成记录环境的AC1

2026-10-25，用户另行协调授权的一次run03使用冻结production f032 / observer cdbe。main PID30596、occupied child PID17836的receipt均passed/exit0，coordinator ObserverExit0、PreservedStateUnchanged true。根确认两PID已消失、session结束并告知用户可继续用电脑；本记录不授权任何后续实机动作。

**只勾选34原AC1，限定下述版本/布局；AC2–6仍全部open，Progress保持in-progress。** Blocked by03/05、35code-only claim、35/56 resolved（原主线31/48）不变，不合35候选或认领36。run01/run02仍保留各自失败结果，run03不回写其raw或证明run02缺失After/根因。

## 独立核对与实际身份

raw目录 `E:/RIIR/TrafficMonitor-rs-notes/native34-first-app-f032c3f-20261025-run03/`，同名外部 `-inventory.json` SHA256 `480CA1D9780B8CC9AA22ACEBF3D62D9C515291A48E023E01848F048B1AA87F7F`；merger独立核准全部21项size/hash，读取main/child/coordinator、保存的startup与日志，并查看taskbar-only PNG。

独立saved-evidence audit：`E:/RIIR/TrafficMonitor-rs-notes/native34-run03-independent-evidence-audit-20261025.md`，SHA256 `3E229ECCD6CCCB05060B63FC0432D637C9503D39D68F2F1211AF363F5603F52A`，建议只完成AC1；merger已读取并核对其结论。main report SHA256 `4AFE2BD57E5A29A2686E77C4F74DBD90FDC3E94B34F9C17691347C756BBDD0C3`，child `74993DA3888D538F6748E4883A4426BCBE7AEFBF602365DD3B4FA09F5CEF628D`，coordinator `7F258E888EB26BC70A552DA59E1347EEC4995150BB215A9CAE06F37CF917E05D`。

真实production代码为 `f032c3fcb25c3982ef6672aae4094dbd713ee695`，正常independent-data wrapper BuildID `0.1.0-f032c3fcb25c-1792946980595`，EXE SHA256 `FBED44B5A4C3A2910BE5B2F32719739F15FC7F6B8484E94F671E9CBA1F73CC2C`；observer `cdbe441138c1ab783d827f35d5a1db988e92ba71`。不是35候选，文档HEAD不是新binary身份。运行普通权限、独立run03数据根。

环境为Windows11 x64 build26200.9457、主屏横向/native-style左对齐任务栏、DPI144/150%。SAB任务栏增强已由用户禁用，但SAB3.9.27 DLL仍加载；不宣称wholly-uninjected Explorer、已卸载SAB或增强SAB路径已由本次重验。

## AC1的实际证据

同Explorer PID12972 / birth134374137817442535，root HWND65810物理 `(0,1528)-(2560,1600)`。main owned HWND8194342是root direct child，view `(0,1528)-(371,1600)`，Bridge66182 `(371,1528)-(2560,1600)`，ranking null。三个numeric/无Sampling/stable-geometry启动样本先于baseline与occupied probing，原UTC间隔1105.2001/1111.2862ms；未来owner layout未冻结。

`taskbar-smoke.png` SHA256 `B7D2982FC5D4CF9B5B4E28F28257354F41893C99B5F3BC4C15A6F29F2E578774`，独立audit与merger均视读：白色预约strip内Upload/Download/CPU/Memory完整可读，Start/apps向右移，右侧tray/date/clock完整。actual owned Win32 context menu shown、public Open40001打开desktop、Exit40002正常完成；未执行physical mouse clicks/double-clicks，不能声称逐一人工点击全部菜单项。

child17836正确拒绝pre-reserved Bridge，no owned view、surface前后均left371且HWND/PID/DPI不变，`occupied_host_refused_without_resize=true`。main退出后child removed、Bridge恢复原fullroot `(0,1528)-(2560,1600)`，closure为 `native_bridge_full_root_restored`；原log有detach `Ok(Restored)`及两normal_exit ok。main/child实际exit_code均0。

## 其余条件和保留范围

configured20秒watch完成，25ms polling、保留一个visible-layout event；这只是sampled geometry，不是连续像素覆盖或reconstruction测试。notification-width仍 `unknown`，只有单一468px值。没有full-row/压力、居中/widgets/占用变化、系统DPI过渡、Explorer重建≤5s或Native10/双屏实机证据。因此AC2布局变化、AC3重建、AC4兼容限制、AC5其他classic/SAB路径不退化、AC6布局/重建耗时矩阵均不勾；一次基础支持观察不能替代这些条件。

selected15路径/11存在文件及2个app-owned Run值的preserved-before/after字节相同，SHA256均 `7F6A89840F9184691E36045C68956EB9DAD61947983E57B143BF77C2CA97FAC7`，不扩大为全部用户数据/注册表。原f032完整taskbar33/strict all-target Clippy/build及placeholder前core42 full503保留各自身份，不因本次实机结果加总或改称新fullsuite。

本次merger仅Git/hash/保存证据阅读及Markdown更新，无source hunk、build/test/live query/UI/Explorer/鼠标/SCM/service/UAC/网络/cleanup。35仍独立准备union PowerShell合流，不在此提交中接收；无36claim或新的物理环境证明。
