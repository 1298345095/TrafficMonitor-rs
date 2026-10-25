# Native34 v3 minimization：taskbar-on RED，taskbar-off control clean

2026-10-25，沿用用户away期间对已准备、有限普通测试免重复方便时段询问的授权，根分别执行一次taskbar-on/run03与taskbar-off/run04。两模式均使用同一冻结20a app；在各自独立private DataRoot复制同一seed，`visible=false`，全部profile字段核对后仅 `taskbar_visible` 不同。未改用户全局配置；两个独立比较不是retry。

冻结packet `E:/RIIR/TrafficMonitor-rs-notes/native34-boundary-feedback-20261025-v3/manifest.json` SHA256 `C105434A12B835FDDAA2CD90E8B29C814ADE5D1E224A987211E2F2013FCA4D76`，driver `BACD5A6F233435D4256A404762B85DF6A521690F300F672ADAB8A0D6CD4C1CC1`，wrapper `5D8A4312BE5D4185DBE117AA5A9F4AA884CEDF25623303005BDA980021FEC3C5`。merger核对34项packet及双方PASS reviews；app SHA256仍 `EFD21E49DBB4F097DD304E5722E0B8F271D01EA5CAA000E2B8E320CA14B5AE86`，canonical生产输入仍20a，未重建。

raw均位于 `E:/RIIR/TrafficMonitor-rs-notes/native34-boundary-control-20a3f32-20261025-run03/` / `run04/` 及各自 `-root/`。每份stable inventory的23项和inner inventory的17项size/hash逐项验证；run03 stable SHA256 `74F05620E783CA1E50AF2166E26259A6AE13F9175BDEADD85FF82F7D16F1E04E`，run04 `F01F03E011F155D122787EFCD58994761D8F2E6CBF296769AD35F2F7EFE862C2`。原receipt分别为 `EE12F489B9E3E4E3C84C36272FB184C00374EBE0196171022851A1A792F84092` / `0347FDC0F83DF034BFCB23979EEF569D3BC24FF45AC7E512B0274275E411A802`：mechanics passed、failures空、cleanup全true，`pending_HITL` / causation unassessed保持不改。

每次比较的12fixture HWND在18个capture-side states保持相同，每帧before/after metadata一致；两次之间重新创建fixture，不冒称跨run为同12个句柄。root65810/Bridge66182、Explorer12972/birth134374137817442535/DPI144相同。两模式均hidden controller、一个allocated/零visible own Floating，own-log ready PID正确且无floating-load failure；这是profile readback、日志与窗口后果证据，不是直接读取内存flag。on有一个可见taskbar view4524662/371px reservation；off无taskbar/ranking view、full-root Bridge及明确user-hidden reason，numeric readiness N/A。

merger查看全部18张保存图像，符合独立agent-vision audit：run03六张WITHOUT/AFTER边界干净，三张WITH约原图x2110–2290应用/overflow与通知符号交错，三张四metrics均完整可读；run04九张边界均干净，intentional off不应有监控strip。独立报告 `native34-boundary-v3-minimization-independent-visual-review-20261025.md` SHA256 `B15F1C39F3B96861F61DD8E0D8BA7FD457A2363D5B380CEC4185A500E76665B9`，agent-vision JSON SHA256 `BA986C04DCF44134DA5B42F23D7817CBE2646BE52A5B8B955136FA93E927AE91`，human confirmation false。

症状在visible floating UI移除后仍存在，而在普通app继续运行但taskbar disabled的样本中未出现，故关联收窄至这些session的taskbar-enabled path及其后果。hidden资源/tray等效应仍存在；没有reservation-only因果或根因结论，也不证明连续像素行为。off是诊断control，不是显示/tray-fallback验收。

run03 main25900/birth134374346930332008、driver34500；run04 main36628/birth134374347430940062、driver35432。保存receipt记录两main正常exit0，outer DriverExit均0、TerminalError null、preservation true；根完成会话时另确认exact app generations gone。两run的12fixture移除/full-root Bridge `(0,1528)-(2560,1600)`/DPI144恢复，selected15路径/11存在文件/两个Run值的before/after snapshots逐字节相同。旧失败/partial与run02 raw不覆盖。

34 AC1保留、AC2及其他剩余条件仍open；03宽度、35/36物理matrix、Progress/依赖与35/56 resolved（主线31/48）不变。本次仅MD收尾/hash/Git/保存证据读取，无source修复、build/test、runtime/desktop查询或cleanup。
