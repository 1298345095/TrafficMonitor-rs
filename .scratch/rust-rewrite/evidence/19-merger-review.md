# 19：代码合流复核（未闭票）

2026-10-24 专属merger从clean `7788c2e71ac414652eda695db4f31d85df290030`，以`--ff-only`合入作者 `codex/ticket19-process-history` 最终 `c1383dcfb83a40096ffd28577c5a0d46116de194`。作者managed工作树与集成树合流前均clean；作者已包含上述root，未合41候选或认领20。本文及README仅为随后docs收尾。

## 身份与原始变更

- 最终受测源码为 `9950341bc2b1126034341c4fc895bee4bb597825`。final与995的 **1,066个tracked非Markdown对象逐项相同**，差异仅作者两份Markdown记证；没有用原69项候选替代995最终门禁。
- src tree `a0c0c2a34338b3b90688746fbbf9bb0e2a5e32c4`；tests tree `526538feb6e8f91fd7e3ce70c98e42c7d813662a`；Cargo.toml blob `e57bbcce1e5b236493e064e1e173170def5eac79`；作者evidence blob `e8dd40870a7421cd4baf6f9f79dd81455cd2e5e3`，均独立匹配。
- 外部manifest `E:/RIIR/TrafficMonitor-rs-notes/ticket19-process-history/candidate-final.json` SHA256 `C87B0637AD936DF39714AABFB1B9061E127F6587F96E14E01724A224E456F4FF`；其6份preserved材料逐项hash匹配。原69项candidate /原PASS /后续P2 /真实红绿 /独立closure均保留，原Standards的相对路径缺证据说明未改写，后续closure另补核外部原件。
- 已检视root→final原生产diff及d103→995窄修复：桌面显式用户目录 /独立worker在最新视图合并前累计有效interval；本地自然日范围、字节与session/sequence围栏、后台查询排序、历史行禁实时操作及native详情入口均属19范围。退出handle直接关闭共享admission、FIFO排空后join，不再等无关服务管理callback返回；无新生产fault命令。

## 两轴审查与P2关闭链

原件均在 `E:/RIIR/TrafficMonitor-rs-notes/`，merger已读原报告及closure并匹配manifest SHA：

| 原件 | SHA256 /结论 |
| --- | --- |
| ticket19-spec-review.md | C6A326B419BDBFB23BF1A03D65EFB0E166C8DED8A5938A160A1F667558166CEC；原d103 PASS0 |
| ticket19-standards-review.md | 3868FD83AA89F02FEAEFA5F07C37FCB6FC9F9B4B991F35DB6D75790D1E19CB5A；原d103 PASS0 |
| ticket19-spec-addendum-shutdown.md | B4A4C28B5158430D2370B514BA79DFB0517D62357CBF3F52D9F2BCDF674DDC8D；原P2保留 |
| ticket19-spec-shutdown-closure.md | 2DB710F298487716FBC6E72B9A2B3FAF46C629AE4ED6237601EE999D19B7B21B；995 P2关闭 /0新发现 |
| ticket19-standards-shutdown-closure.md | 31C52F2576EC5D09149667F92C0CD48603BFE5E8B659538994CA8F1DA7F12952；995 PASS0 /补核原证据 |

原P2为管理backend阻塞时历史join等待controller的Quit消费；不声称Manage清除client后仍保留采集lease。`12-shutdown-red.log`真实Timeout /0pass1fail及`12-shutdown-green.log`的1pass已核，另有related2pass /recorder7pass；fixture失败时也释放并join管理callback，不运行真实UAC /SCM。独立closure核共享可移除sender与短锁，保证已接纳Observe /Query先于Shutdown，关闭后所有clone不得再入队；本次仅读原日志，未重跑。

## 唯一最终门禁与合流检查

root已在精确995执行fmt /strict all-target Clippy /locked offline串行all-target tests，result三项exit0。merger独立重汇原始 `15-final-all-targets-9950341.log`：**81个outer harness，308 passed /0 failed /7 existing ignored**，与 `15-final-gate-summary.json`、`15-final-gate-result.json`相同；日志SHA256 `3182D3044FCA50F351199D5372435F0AEB9D7CD9F90A83E410A244D874A81275`匹配。路径均在上述外部 `ticket19-process-history/`，Clippy原日志正常Finished，fmt原结果0。

该门禁使用 `C:/Users/ctrls/.codex/tmp/trafficmonitor-build-ticket19`，incremental0 /jobs2 /默认dev、test debug2。旧E盘112失败及原candidate69验证链不覆盖删除；本merger没有清理cache、重建或重复suite。ff后仅`cargo fmt --all -- --check`与Git diff whitespace /对象 /tracker边界检查，均通过；没有native /UI /服务 /网络操作，也没有读取真实用户流量或历史。

## 正式状态保持

19仍 **in-progress，原六AC全部未勾**；Status /Blocked by10、11原链接保持。10的实际TUN条件未完成，31 /48 resolved不变；开工例外仅允许编码，不是父票或子票closure。41仍在独立树准备审查，本次没有合入其代码；20及其他票不认领。实际安装服务历史采集、实际TUN、真实时区切换、旧插件导入及日常试用均未冒称完成。详细计量与未实测边界见[作者代码证据](19-process-history.md)。
