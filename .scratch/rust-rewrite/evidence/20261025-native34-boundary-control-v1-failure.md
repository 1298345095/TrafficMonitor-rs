# Native34 boundary-control v1：FAILED，另记正常manual cleanup

2026-10-25，用户fresh explicit yes后，根仅运行一次冻结v1 coordinator `2FC7E407317B36F895B09DA66F28EE4548A1506A0CA31AD980ACDE0DA5C9086B` / manifest `0EC3067F38992675D8AC48A72AD8CEF2DD7CE557221103C2B10251FE4AC43305`，无retry。原mechanics为 `failed_or_incomplete`、visual verdict `pending_HITL`、causation `unassessed`，没有完成whole-app differential比较。

raw为 `E:/RIIR/TrafficMonitor-rs-notes/native34-boundary-control-20a3f32-20261025-run01/` 及同名 `-root/`。外部 `-stable-inventory.json` SHA256 `BB0EE258A0C591A0B9D6474900E16F5495484D336C7F554CF10BAC31D2D2169D` 内18项size/hash已由merger逐项核准；原失败receipt SHA256 `1FC9E156F47F6DD07D87D4DDADE4C1F7D0D9021B6A15E5384DB2CB6315B94CDE`保持不改。

## 失败链与证据限定

- WITHOUT/BEFORE三帧capture完成；每帧前后metadata一致，root65810/Bridge66182均物理 `(0,1528)-(2560,1600)`、Explorer12972/birth134374137817442535/DPI144，固定12fixture HWND保留。它们仅为standalone unreserved数据；WITH与AFTER阶段缺失，没有paired-control verdict。`cleanup.png`是finally时点截图，不是完成的AFTER三帧。
- app启动后，在查找owned controller前，v1 line193用OrdinalIgnoreCase raw string比较MainModule路径与固定 `E:/...` 路径，报 `Launched image differs from pinned executable`。根后置canonicalization/身份核对确认Windows反斜杠路径指向同一固定EXE、SHA256 `EFD21E49DBB4F097DD304E5722E0B8F271D01EA5CAA000E2B8E320CA14B5AE86`且private DataRoot CLI正确；这个后置qualification不回填原失败receipt，也不表示产品image不匹配或crash。
- early startup的finally再报 `app_cleanup: No owned controller available for normal Exit`。随后line237对仍active的private `_rCURRENT.log`执行Get-FileHash触发IOException，工具stdout最终暴露该terminal error而遮蔽前面的primary failure。root DriverExit为null，不猜数值exit code；`driver.log`为空。
- `operator-qualification.json`明确是operator从exec output及保存receipt补充的说明，**不是captured stdout替代品**；SHA256 `D14CB3E9F1CC5126E49A720A626F5A3B9EFA409311A881F20CACE90A05D35CEA`。原v1静态PASS reviews仍是construction阶段历史，后来暴露的path-format contract未被它们预先覆盖。

## 后续正常退出单独记录

根先手动核对实际image/path/hash与private CLI，再向PID39304/controller3279670发送owned public Exit40002。`manual-normal-exit.json`记录UTC19:35:23.6878449正常exit0，SHA256 `F707AA039B6C4301F47045BC358C31E1E1ED2151F202778DC7E470CE78D1E619`；没有forced kill。

UTC19:36:11.4739815的 `manual-cleanup-postcheck.json` 确认39304 gone、12fixture HWND全gone、同root65810/Bridge66182均full `(0,1528)-(2560,1600)`/DPI144，HostRestored true；SHA256 `48D476DE05789149DED1160808A33B03D39AF522B0D6B76686EB1C54533B3C61`。早先receipt的 `cleanup.app_exited=false`保留为该时点事实，后来的manual success不把v1 mechanics改判PASS。

root-coordinator及byte-identical preservation snapshots记录selected15路径/11存在文件/两个Run值不变，限定这个选择范围。source20a app不因helper失败被记为crash/变化；没有app/tray/XAML或OS因果结论，上一occupancy视觉crowding仍待诊断。

session已结束，用户可继续用电脑，无新actual permission/自动retry。根已确认路径表示契约漏检，v2只在离线helper RED/GREEN及双方closure后再协调，不在此提交修复或执行。34保留AC1、AC2及03通知区宽度仍open；35/36原qualified AC/matrix/依赖/in-progress与35/56 resolved（主线31/48）不变。旧failed runs/门禁不改。本次merger仅hash/source/保存证据读取与MD收尾，无source fix、build/test/live query/UI/输入/Explorer/DPI/theme/service/SCM/UAC/网络/cleanup。
