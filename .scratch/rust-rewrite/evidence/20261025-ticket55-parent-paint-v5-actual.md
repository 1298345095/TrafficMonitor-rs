# Ticket55 9a5/V5：captured scope通过，full55仍未闭

根仅执行一次reviewed V5：已接受product `9a5c967ddbb7af3224408f8493c536c9f65acbef` /BuildID `0.1.0-9a5c967ddbb7-1792971497225`、app manifest `D8D3F3B149BE2FFCBF034317589F31CA214753AB073BA1A1DD68AE735F84E55A`，配合去除explicit WM_PAINT send的observer V5。product双PASS以及observer semantic/final-binding双方PASS在actual前完成；verifier manifest `523658CEA13644DC86E8EA881A5CF81BD7FAA50C52A3344AB5B4D71212B35384` /driver `C9AFF272910B5602847C6B1A03B1702CFDE0216561CA4C50CC53315400AC53F7`。既有ownership/GetDC/GetPixel/finally release、500ms settle和partial语义保留。

raw `E:/RIIR/TrafficMonitor-rs-notes/ticket55-parent-paint-9a5c967-v5-20261025-run01/` 及 `-root/`；merger逐项核对八packet、21inner及agent receipt绑定28raw/outer files size/hash。原receipt `79E36F8D4584C0B6116E82A8D3E8FE3A4BB580C86B291659FE38926AB8C996D6` /inner inventory `B4B6C20376B36DD6E1F92ECB87E624889C834C19ED90970FC2BC29FD858E754E`：mechanics passed、failure/capture/report errors空，raw `pending_independent_review`不改。

独立八原图[audit](E:/RIIR/TrafficMonitor-rs-notes/ticket55-parent-paint-v5-actual-independent-evidence-audit-20261025.md) SHA256 `FFC808E4D6F8E361A2A2253C184FB3B8127218E1C6B04F3DA9D0F465C7DDB47C` /agent-vision receipt `DA8546887D4911FAA36446B7C95FD87406F66DF2CE38B1C8F871FD512E37C58A` 判定**PASS within captured scope**：Light/Open、Dark/Open、Dark/Reopen、Dark/Restart四Details均完整三行含 `interval.`，无visible status/button overlap；四Ranking empty-data/body/button labels均可读，含Close，没有显著旧restart translucency。human confirmation=false；这不保证连续像素或其他场景。

merger核准四native readbacks均为完全相同的原始英文（含CRLF及 `interval.`）；DPI144/720DIP宽Details1080×960、status90px、四button gap6px。forced Light/Dark ListView和Ranking sampled palette、67identity/declared-ownership witnesses、Options公开Apply保存及Dark reopen/restart有保存证据。Driver27600 exit0/TerminalError null，15selected路径/两个Run名snapshot逐字节相同；first34372/birth134374454699527180及restart35552/birth134374454725919662均observed normal Exit0与matching logs，input pins/DPI/app cleanup全true。

与V4相比product clipping styles和observer都变了，**不能隔离哪项改变影响旧missing glyphs或证明V4精确原因**；旧failed/partial/raw及其unknown cause保持。当前支持service-off/empty-data/forced Light-Dark/DPI144的status/readability修正及reopen/restart，不外推System mode、populated selection/connection、import/failure、physical matrix、原parent dependencies或full55。

55 AC/Progress/Blocked by、35/56 resolved（主线31/48）和Native34 pending architecture问题不变，无新增gate或决定。本次只有docs/hash/保存证据读取，无重复Cargo/build/native/live动作；managed worktree归档由根另行处理。
