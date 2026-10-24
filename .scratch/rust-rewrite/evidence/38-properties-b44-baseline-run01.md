# 38 Properties对照准备与b44 baseline run01

原始UTC为2026-10-24；旧794可见运行的“桌面 / 此项目的属性未知”及清理见[原失败记录](38-visible-failed-run-01.md)。本次只收已有材料，未合debug branch或任何runtime、未build / test / native / UI。

## 准备审查与路径P2的先后

5072候选 `5072c850bc16ed3e3586b704513ceb0f6b72ca6c` 仅新增对照example，原两轴静态PASS均保留。随后Spec addendum明确承认原PASS漏核baseline路径字面：5072的forward slash与历史失败请求的backslash不同，canonical/file hash相同不能证明UTF-16相同；这被记为新的P2，不改写成早已发现，也不认定斜杠是产品根因。5072包没有launch。

b44候选 `b44a09b2dab5c463fbe5f455f17a052dbe46b8e8` 只将TARGET改为raw backslash literal。两轴窄closure PASS / 0 remaining：目标与旧fixture字面相同，90个UTF-16单位，未终止SHA `fe006b706cfa207b85d36b25604913a5476ebb2044b95e5816cc37e4c8986295`，加NUL SHA `a797212c2b8c723f737bceba3046adf92f7b29e79f6ea7f5bf591b9626c5b70d`。两包各7份receipt文件均经本次hash核对；production backend仍为794、source/Cargo/tests不变，没有把该debug代码合入root。

原PASS、P2 addendum、两closure只证明准备边界；b44 receipt的 `executed=false` / “neither executed”是冻结前状态，不拿它覆盖随后实际结果。

## 已授权实际baseline及结果限定

根协调新授权后只启动一个baseline：BuildID `0.1.0-b44a09b2dab5-1792819083327`，PID36584 / birth FILETIME134372929075283874，worker TID17232，原创建handle保留。该程序没有实际GUI主窗 / 原主消息循环，未执行此前Locate，也未启动原target子进程；它与原manual GUI是不同上下文，不能直接把结果差异认作原因。

四条事件依次为：start **05:21:47.679Z**，before_call **05:21:47.681Z**，after_call **05:21:47.741Z**，normal_finish **05:22:45.146Z**。60ms覆盖production perform的预检 / COM/native路径和teardown，**不是纯ShellExecuteExW耗时**。结果Dispatched只支持binding BOOL成功分支；HRESULT / 数值hInstApp仍未捕获。

用户在 **05:22:45Z** 报告 **“什么窗口都没有”**。本轮没有窗口枚举或截图，不能据此证明没有创建任何HWND / broker窗口或handler未运行；实际Properties验收未通过。原“桌面 / 此项目的属性未知”确切症状 **未复现**，根未授权PIDL variant；没有variant.request / 第二call，事件calls=1 / variant_called=false。

用户后来经根澄清，该报告**包括主窗口**。b44诊断本来隐藏console且没有创建details应用主窗，根在试验前未清楚说明这一预期；保留“没有任何可见窗口”的完整报告，不缩窄为只缺属性页，也不把未设计的应用主窗视为产品GUI启动故障。后续若恢复真实GUI host，需由根明确协调用户会看到的窗口，不能用本轮推断结果。

reply后约 **57.405秒** 由根显式finish.request结束，不是180秒deadline。原handle在 **05:22:45.1607581Z** Exit0，stderr为空；EXE SHA `69ebf65e69c4600c97f81362901dd1c2e00408f83cf1b0e5da94cbaaca928463`，原target SHA `3525e8a8cf00aceb924dae22ec5f81fcea52b864e3039e4aae62d0f618ac3d3f` 均未变。没有Properties重试、UI输入、结束进程或生产修复。

## 外部原件与核对

原件根 `E:/RIIR/TrafficMonitor-rs-notes/`；analysis目录为 `ticket38-properties-b44a09b-run01-analysis/`。其inventory的 **10组original/copy** 大小 / 原始SHA / 单列LF SHA全部匹配；两包、target、b44 source blobs及UTF-16身份已静态核对。以下仅存文件身份，原log/source/launcher不复制入repo：

| 外部相对文件 | bytes | SHA256 |
| --- | --- | --- |
| ticket38-properties-b44a09b-run01-analysis/SUMMARY.md | 6950 | 1fc48ad24f611fdf38db9f9d58b2fd7173c90a5c4f8aa160ffb4948f10d5c66c |
| ticket38-properties-b44a09b-run01-analysis/inventory.json | 9943 | dfa764791d648f456e3507a4201823b078317305a74b60621112318ca5bdb81e |
| properties-differential-5072c85-20261023/receipt.json | 2222 | 01df60671ff0aec681bf2504870eec92fd7201a8d66f0016e8a58ec3ae13eabd |
| properties-differential-b44a09b-20261023/receipt.json | 2587 | 6429403a226c4df1e9d5917320681acb02a1f99d5b7d78a95b6e146fffda2c84 |
| ticket38-properties-differential-spec-review.md | 1981 | b377624449dbd191e69eaa89cf8e157a58643adbecd7ae3c61ca06d446bc6870 |
| ticket38-properties-differential-standards-review.md | 2417 | 4d56f6100686f40d0aad73ee5b7cb0e7ca8fdfcf2d407229b8c45d250a42b0a4 |
| ticket38-properties-differential-spec-addendum.md | 2776 | 7989264d30bfbae739955d6ad02d783058c85742610cb3610ac9efe4f209600e |
| ticket38-properties-differential-spec-closure.md | 2011 | 6d58b6978c4c4e190ee87209aad8c094ccd6d1b8703e6719d376ff336318fa73 |
| ticket38-properties-differential-standards-closure.md | 1756 | a34d57e775df821d8f0401698cd5017dad4d0c7d732b0e6ebfa1430a3aba8743 |

38仍in-progress，AC / 27-of-48不变。该最小baseline尚不是原确切症状的red loop，不能用它评价未运行variant或宣称修复；原5072 / b44包及原Desktop失败均保留，下一轮由根另作具体安排。
