# 41：ETW占用代码合流复核（未闭票）

2026-10-24 专属merger从clean `05eb2501ed5c2b8953e22f693cac15f5b7b2ced1`，以`--ff-only`合入作者 `bcb4cd129bb52c4688471709dccb0e113152a763`。作者managed工作树与canonical合流前均clean；latest root已包含于作者final。本次只合41，20仍在作者独立树实施，没有合入20功能代码或认领42。

## 精确源码与独立审查

final的 **1,067个tracked非Markdown Git对象逐项等于双审源码 `cf7f3a3a08f3631170273e77d74ac26404395901`**；cf之后仅吸收root README与20认领文档。src tree `816804b4080c74d592fd1a29b63db67530f41769`、tests tree `526538feb6e8f91fd7e3ce70c98e42c7d813662a`、Cargo.toml blob `e57bbcce1e5b236493e064e1e173170def5eac79`均已核。原19历史关闭admission和durable ownership边界仍由独立审查核对保持。

外部原件均在 `E:/RIIR/TrafficMonitor-rs-notes/`，merger已读两份报告并固定身份：

| 原件 | SHA256 /结论 |
| --- | --- |
| ticket41-spec-review.md | 333B8A812154CEEAFA1E6CD6DFAB28FE188D976776036DAE69E1554A3E8954F7；cf PASS0 |
| ticket41-standards-review.md | 0502B0919EF76AEE0E6AB292B2F92A23EFF56971C8EBB6C70C4453CAC8CC9E93；cf PASS0 |
| build-ticket41-candidate-cf7f3a3/manifest.json | FA3C9E74B78BBBAD561AD71ABBC55195878000B12008645F9C92A6AB71C009A9 |

manifest的cf完整tree `8c9fa397d90595396cf618ecc2f28f97941175b4`及冻结EXE /PDB /change.patch三项hash均匹配；API研究SHA `2D07992DC99001151CDF419D48D5BBCB03AA260AEE75C24A26066924A1C9143F`匹配。原829首冻结、各slice失败 /临时debug与cf最终72项作者针对性结果保留，不将其当作root全gate或真实ETW共存。

两轴认可owned-first /仅183查询固定名、attached无foreign controller handle、配置 /schema /未知owner /同consumer heartbeat分别证明、能力不足不伪零、恢复新基线 /backlog cutoff、原因传至IPC /可滚动panel的实现边界。两位审查者未运行测试或native操作；实际受控外部session共存 /退出清理仍pending。

## 唯一全门禁与计数更正

root对精确final（runtime等价cf）完成唯一全gate：`build-ticket41-root-final-result.json`的fmt /strict all-target Clippy /all-target tests均exit0，result SHA256 `FB46B163BB14022CC4C147E1A6AD1CC65C216B27AAFE07F7FCA2FCBB0B719AC1`。target为用户清理E盘后指定的 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket41-target`，incremental0 /默认dev、test debug2。

merger独立核原 `build-ticket41-root-final-tests-bcb4cd1.log` SHA256 `1F31BC41A1C0F6155B8A0DB45F1833548AF0B6AA46421B41C624C04C8E795AB5`，发现原summary的80 /316漏计：stderr的network_protocols Running在:407先于stdout的network_details五项result:414，按最后Running覆盖归属会丢失network_details的5pass。这不是nested child或失败；全部原始结果仍在同一个日志。

正确总计为 **81个唯一Running /81条result，321 passed /0 failed /7 existing ignored**。另核81条running-count合计328，与321条test-ok /7条ignored及result总数一致。原 `build-ticket41-root-final-summary.json`（SHA `7D23705FDB13B18DBF47E34010F63AA8B275E9923679530A94189561D0647EAE`）保持原样；root另存FIFO对应全部harness的 `build-ticket41-root-final-aggregation-correction.json`，SHA `F2160992D5CD3CEE0783D615A4C37C6ED86FC55CD00A46DD064014F40B12AE72`，与本次独立重汇一致。未因摘要错误重复suite。

ff后只做`cargo fmt --all -- --check`与Git diff whitespace /源码对象 /tracker边界核对，均通过；没有新build /suite /ETW /native /UI /服务 /UAC /网络操作，没有清理 /搬移cache或读取真实用户flow /历史。

## 状态保持

41保持 **in-progress、六AC未勾、Blocked by10不变**；10实际TUN与41实际受控外部ETW共存仍未执行，正式完成数31 /48不变。20仅原已授权独立实施，不因本次合流完成；42 /43的传统采集不在本次变更。原票、原审查 /失败 /门禁日志均保留。实现范围与未实测项见[作者证据](41-etw-session-contention.md)。
