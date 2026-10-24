# 46专属合流与原六AC闭票

从clean integration `87dd51bbebe58af6909bbeda0fcd0eae66c2e683` 以 `git merge --ff-only a2f086e2c015a1e964a0da724b409411ddd8f382` 合入，无冲突。父票11 / 24已resolved；按[46原六AC](../issues/46-interface-localization.md)及[实施记录](46-localization.md)逐项复核齐备，正式resolved。Status / Blocked by不变，完成数 **28 / 48**。

## 精确源码与冻结门禁

- 受测runtime `1420c4a4d6b1609655bccbe9f22db76abd983b8c`，Git tree `92649830ee26d465b81e12c09209b9dbdfb94120`；final在其后全部变化只有tracker文档。按 `ticket46-freeze142-inputs.txt` 的 **187个对象** 同时比较受测 / final Git对象，src、tests、Cargo、examples、build / manifest及中英help / project资源均逐一相同。
- 外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket46-freeze142-receipt.json` SHA256 **`577288BF4EA11CC46631E12235FB753DAA27FC996250983BF9A592D89BB6E1E9`**；所列 **15份原始材料** SHA全部匹配，包括完整门禁、两次失败、诊断、原报告 / closure和input清单，未改写原件。
- 独立按Cargo的外层 `Running` section取最后summary，逐项与冻结gate-summary核对：**77 outer harnesses / 280 passed / 0 failed / 7 ignored**。没有把复制的child-output再次累计。7 ignored不强制开启，strict all-target Clippy / fmt / diff门禁完成。
- 合流后 `cargo fmt --all -- --check`、工作树及 `87dd51bb..final` diff check通过；没有重跑suite / build / native / UI / 服务或为docs尾部新增门禁。

## 两轴关闭与反馈链保留

原932 Spec P2为三条应用自写路径reason绕过英文catalog；实际perform早退red→green后补齐翻译，raw OS/provider/path仍为数据。原Standards P2历史日期行重叠与P3英文嵌入文档BuildID输入均实质关闭。两份独立窄closure固定932→142，均PASS / 0 remaining，原报告不覆盖。

实际Host Replace fr-CA后重开语言窗的red（选中1而应3）及green保留：show/reopen重读pending，保留未知tag、先clone再保存，当前locale仍immutable，下一fresh进程生效。外部 `ticket46-reopen-pending-red.log` 1745字节 / SHA `c6e8c44903fd94d20df25eccb30c0c7389c45f890e069b00cc5e999e0e7bfd5f`；green549字节 / SHA `fabc53ed9eaecfa01750f1786bf7c7e95bb223ecc3ac7b143afde553b57f056c`，本次读取核对。

原完整gate的固定中文caption假设失败、第二轮DPI fixture ERROR_BUSY失败均保留，不记为产品当前桌面事故。诊断在应用HWND已销毁后观测到自身线程COM/input message-only窗口；最终改为专属GUI线程持有private desktop至正常退出，caller join后checked CloseDesktop，保留原生产DPI / context / 几何 / 字体 / 保存重建断言。原链5/10失败、修正后10/10通过是已有诊断记录；没有销毁OS辅助窗、吞错、sleep或retry当green，本次没有重复它们。

## 原六AC及范围

1. 一个统一pending选择 / 保存，下一启动只读active catalog；主界面 / 任务栏菜单 / 设置 / 进程详情 / 悬浮窗接同一选择，不做live系统语言切换。
2. 实际English map **1032词条**、中文回退及基准资源映射明确；不把原18文件 / 17tag说成全翻译支持。
3. 缺语言 / 缺或空词条 / 坏JSON / 占位符不符明确FallbackReason并用中文非空回退，参数数据保留。
4. 缺省内置标签才翻译；用户override及INI/XML明确文字保留，未用字符串相等猜来源。
5. Host16 retained语言导入 / native选择优先 / 显式Replace / 新版修改保护有回归；进程 / 签名 / 操作 / 归属地跟随统一active语言，20旧PNM导入独立。
6. 独立English/CN child及private production控件验证重启、真实reopen、长文本 / GDI尺寸 / 无重叠布局；无旧语言ABI或翻译API。已有失败和修正链保留。

40可在本稳定startup text/format契约上继续实现自己的UI，不是46原依赖；38 Properties可见失败、10 / 14实机条件与23 / 48仍独立未完成。f457服务批次的清理消息仅另记于[该批次准备 / 状态记录](10-14-reacceptance-preparation-f457.md)，不扩写fault pass或将该旧包改标为46运行。作者worktree因40吸收中暂留，未归档。
