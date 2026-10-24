# 10 / 14：f457固定复验包静态准备与双审

包日期20261024，**静态准备阶段记录**。源 `f45721c03ebbdf2bc37b77941542f83aac3b9196`、Git tree `0d8fdc9cbdc1c15a864e072998d2efdf8a30b887`、src tree `54c810a2837cf76aa4755cc384cdd3e27c100458`已核。准备完成时根只发新的4-UAC时段问题、尚无答复 / 未安装；该历史与原receipt保留。**随后用户fresh明确同意四次UAC、根已开始本批次**，最新有限状态见末节；授权来自用户新答复，静态双审本身仍不是授权或10 / 14验收通过。

外部根 `E:/RIIR/TrafficMonitor-rs-notes/process-reacceptance-20261024-f45721c/`。沿既有package / symbol / verify流程生成release x64 CRT-static产品ZIP和新clean-extraction，外部validation-tools独立放置，不放入产品ZIP。两个独立审查均PASS / 0 findings，所有 **78项FROZEN-INVENTORY** 文件本次大小 / SHA再核一致，source inputs Git blobs也一致。原receipt中的 `independently_reviewed=false` 是冻结时状态，后续双审另存，不改原件。

## 实物身份与null边界

声明批次BuildID `0.1.0-f45721c03ebb-1792819016788`；ZIP SHA **`29073F788B55A1013221C44F61BEE1E012C4DA5E68167F59FD1BCA5E18E0E39B`**，原发行fresh extraction核12文件。上述静态准备阶段未launch产品 / helper，即使 --help / --status / --fixture-only也未调用；脚本仅静态ParseFile，没有body / Add-Type / native调用。后续根的新授权批次不回填这些准备时点字段。

| 实物 | EXE SHA256 | BuildID / manifest边界 |
| --- | --- | --- |
| desktop | 69CCF3143E16AB844598BC6AB6D96F327017BFF3D99B8D389DCE357134CD2020 | 嵌入批次ID；实际manifest为asInvoker / uiAccess=false |
| service | F3AD2575983DCDE091FD1F90F238274F3F1578CA997B7906F15B3CAF881FB9DC | 嵌入批次ID；资源目录0，manifest / level / uiAccess均null |
| network_acceptance | 8811700A34789D3038326ABED7AFD2033A3BC83CA650A17556E21A73FDBB97A8 | **embedded_build_id=null**；资源目录0，manifest相关值null |
| observe_recovery | FD6C509611069226C23833EDCD2556D4D7524F139DA0410FF606DB45AA839FA1 | 嵌入批次ID；资源目录0，manifest相关值null |

network helper的declared ID仅是同clean source / flags / build log及exact EXE/PDB、CodeView GUID/age的批次关联，**没有通过archive-symbols的BuildID存在guard**；原guard未改 / 未绕过。其GUID `{4AE4AF7C-3618-4525-B582-0C19CC4BC703}` / age1，observe为 `{943514B5-5FD8-4052-9A11-7FF15DEB7F79}` / age1；其余完整PDB identity见receipt。CLI无manifest不等于已证明asInvoker / token / 提示次数；静态imports无禁用VC runtime DLL不等于成功加载或兼容性实测。未因此改源或重建。

## 计划及授权仍需分开

固定source / tools适用性与旧提议已独立静态审查：新装Stopped/0或never-started/1077后的ordinary activation，不冒称覆盖另一条运行后clean Stop / Start变体；strict UDP4 / TCP6的fresh输出、无其他lease、外部45秒，以及GUI+observer两lease、原生心跳、逐次新lifetime / orphan证据、首2秒 / 第二10秒实测与第三60秒仅配置的区别、清理和独立uninstall同意仍按原计划。

**静态准备时没有新SCM / 安装哈希 / token / lease / heartbeat / recovery / orphan / cleanup事实**，不为准备回填运行结果。现有IPC的connections可能含其他进程路径 / 端点，所有运行raw应留外部Evidence后脱敏分享。旧source33失败及10 / 14未完AC原样保留；随后实际批次与本节静态边界分开记录。

watcher仍dot-source外部绝对路径 `E:/RIIR/TrafficMonitor-rs-notes/service-validation-native.ps1`，旁边副本不是自动依赖。该实际文件本次静态hash匹配准确冻结值 **`78819D8CA3FAED81CBEAC69A900A6AE37B6F4CCDDF5A37F0F7D71CD3F8C46A10`**，未来运行前仍须再核实际依赖。fault副本原字节SHA `AA23E855100CA5FEF27C4A1B7B4FBD69356666A6C02914B49E580D79FF30401B`，旧LF SHA另列，不混称相同原字节。

## 外部原件指针

下表相对 `E:/RIIR/TrafficMonitor-rs-notes/`，仅收必要元数据，不复制raw报告 / 数据 / 用户路径：

| 文件 | bytes | SHA256 |
| --- | --- | --- |
| process-reacceptance-preparation-20261024.md | 9974 | 4bc3a2d166293dfb936cc0d53ff953214b231e41f641b90ac485bf2110b5cf2f |
| process-reacceptance-f45721c-spec-review.md | 3343 | f3d5d4ef7d528db1cd55193041fbe98cd9b0969e4c5cc9f0161a509338f695e0 |
| process-reacceptance-f45721c-standards-review.md | 2742 | 242e56e48913c2a45a668c97d62204dc007880ac1d9286f62b2ba2dca9c8db3e |
| process-reacceptance-20261024-f45721c/PREPARATION-RECEIPT.json | 7295 | 8a9bfb6c4058aca73a8c232c1fece0b3560219de662aa18716cedc502c9279b5 |
| process-reacceptance-20261024-f45721c/FROZEN-INVENTORY.json | 15389 | 2b5cbf9e406f598e0d91b95dc89d26f751ff6d087a3b54e90c55d23dc7c5573d |

## 新授权后批次已开始：仅记根最新转述

用户fresh明确 **“现在可以配合四次UAC”**。根另行实施本批次，截至收到的最新状态：

- UAC1安装完成，INSTALL_EXIT0。
- 普通GUI PID34708，以原handle确认、token elevated=false，正常启用采集；service PID38208 / Running。释放GUI后requests0 / Idle。
- UDP4 strict只运行一次，passed=true / 12 samples / exit0，after-stop Idle及disconnect0。
- **TCP6一次正在运行，尚未读取结果，不预填pass。** 两个fault / UAC2&3尚未执行，卸载UAC4尚未执行。

此节仅据根协调器明确状态消息，合并者**没有读取敏感runtime raw**。原始材料路径 `E:/RIIR/TrafficMonitor-rs-notes/process-reacceptance-runtime-f45721c-20261024-run01/`，待根实际收尾再追加正式结果；不由部分UDP4结果关闭10 / 14，也不从授权推断后续动作已经发生。

各票AC / Progress、27 / 48不变；本次合并者仅文件hash / Git身份 / 文档收尾，无build / test / native / UI / 安装 / 新包运行。实际批次由根独立协调，后续未返回的结果保持未完成。

### 根后续清理更新（46合流时收到）

前一节TCP6正在运行 / UAC4尚未执行为其当时消息，现根明确该f457批次**已卸载，SCM1060；11个owned PID均消失，legacy4及Run4前后不变**。本次合并者只记该明确清理转述，没有读取敏感runtime raw、查询SCM或重跑任何工具；没有在本次收到完整TCP6 / fault时序 / orphan证明，**不预填fault pass，10 / 14仍in-progress**。

46新源码本轮另行合流完成后总数28 / 48；这不将f457旧批次改标为46运行，也不由清理事实替代10 / 14全部原AC。正式该批次结果仍待根分别整理。

### 最终批次及原AC结论（2026-10-24）

前述TCP6正在运行、fault / 卸载未返回均为历史时点。最终TCP6也strict12样本PASS / exit0 / after-stop Idle / disconnect0，与UDP4及旧33 TCP4 / UDP6构成四组合真实strict覆盖。实际仅安装 / 卸载两次UAC、0 fault；协调guard误判Interrupted空public projection，后续observer余65.215秒不足90秒，停止并清理，不是已证实native heartbeat故障，也不补SCM时序 / orphan pass。

白名单after摘要确认11PID gone / SCM1060 / 固定目录及EXE absent / legacy4 Run4不变；Rust只证明采集偏好false及正常退出，不声称全settings字节一致。具体聚合、外部hash及独立原六AC审计见[最终批次证据](10-14-f457-final-batch.md)。10只剩真实TUN同传输provenance，14原未完故障条件不变，两票仍in-progress；readiness R2的34纯数据case / 双closure0仅备下一轮、不给运行权限。当前30 /48由其他票闭票产生，不将f457批次重标为最新source的运行。
