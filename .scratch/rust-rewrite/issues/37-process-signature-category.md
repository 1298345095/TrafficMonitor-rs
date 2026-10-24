# 37: 进程签名分类

**What to build:** 进程详情显示离线签名分类，用户能区分系统程序、第三方程序和未签名程序，验证过程不会卡住界面。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-23 11已完成；最终 `a82ca1e0` 已合，源码等于固定受测 / 两轴审查 `7c2d4a0`，六AC经原始日志及native / 私有生产UI逐项核对完成，Progress为resolved。Status标签和Blocked by链接保留；私有DPI不冒称实际OS缩放或当前桌面37像素验收。

## 验收条件

- [x] 按基准对有效微软签名、其他有效签名及无签名/无效签名作对应分类，覆盖适用的内嵌和目录签名。
- [x] 验证在后台进行，表格初始或尚未完成时显示待定状态，不阻塞滚动、排序和采样更新。
- [x] 重复查看同一路径不会反复执行昂贵验证；文件变化或失效时避免永久沿用不匹配结果。
- [x] 无法访问或验证出错有可区分的状态和诊断，不把读取失败直接伪装成已证实的某种签名分类。
- [x] 分类与正确进程及文件关联，进程退出或 PID 重用不覆盖另一进程的结果。
- [x] 使用各类别和失败样本验证离线行为及界面响应，不引入旧插件组件。

## Comments

- 2026-10-23：按用户恢复实施及允许 11 人工未完成时先行编码的明确例外认领。独立分支 `codex/ticket37-signatures` 从 `49d10640` 开工；不修改 Blocked by，不关闭 11 或本票，不增加 resolved 数。实现接缝为进程 lifetime / 路径关联的非阻塞签名缓存、离线 WinTrust 内嵌及 CAT member 验证、详情署名列；采用已确认接口 TDD。当前桌面、真实 DPI、服务、信任证书存储及网络均不在本次操作范围；原生样本执行另与根协调。

## Answer

2026-10-23在11完成、最终审查源码合入后resolved。[原六AC审计](../evidence/11-13-37-closure-audit.md)及[37合流复核](../evidence/37-merger-review.md)确认：

1. 同源码2个受控native fixture实测Microsoft embedded / CAT member、Google其他发布者，以及Unsigned / Invalid / Unavailable；只接受WinVerifyTrust精确0，从成功state复制发布者。
2. 有界单worker / Pending / 非阻塞try_send-poll和私有生产列回归覆盖滚动排序 / 更新不等验证，关闭不join native调用。
3. 版本 / 有界缓存及验证前后复核，实际修改→Invalid、替换→Verified、删除→Unavailable，不永久沿用旧结论。
4. 不可访问与验证出错区别于Unsigned / Invalid，operation / native status可诊断，既有run log去重回归通过。
5. 完整PID birth / path请求与回写、晚回包隔离及混合 / 未确认组结果覆盖正确身份和文件关联。
6. 各类别离线样本、失败样本和私有生产UI均有证据，无旧插件ABI / 组件，未修改信任存储或执行样本。

固定源码 `7c2d4a0e45992a592dd0abf77fdde02bfbc639df` 的默认全目标244/0/5（既有3+本票2 native ignored），相同源码显式native2/0；fmt / strict Clippy及两轴0发现，final `a82ca1e0a814bc79d1d9c6aa0eed3e05dd0ab687` 与其src/Cargo/tests/examples/build一致。8个EXE/PDB、10 blobs、18 raw及2审查身份已核；脱敏日志CRLF/LF限定见合流记录。

121的真实DPI / 像素只用于11，不冒称新增37列的当前桌面像素；37依据审查源码的独立private/native证据完成原票，不额外增加票文外的日常GUI门槛。后续整体48仍待验收，原Blocked by和Status标签不变。
- 2026-10-23：实现及固定源码 `7c2d4a0` 的验证 / 两轴独立审查完成；全目标 244 passed / 0 failed / 5 ignored（既有 3 加本票默认忽略的 2 个样本 fixture），另经根协调以相同源码运行本票 native 2 passed。真实 Microsoft embedded / CAT member、Google embedded、Unsigned、篡改 `0x80096010`、复制件替换 / 删除及私有非输入桌面署名列 / 日志均有材料；两轴均 PASS / 0 项。见 [实施与证据](../evidence/37-process-signatures.md)。默认 disabled controller 的只读 SCM query 在允许范围内，未执行 SCM 写、服务启停 / 管理或 collection 请求。仅完成编码、自动 / 受控验证，不关闭 11 / 37，不修改 Blocked by 或 23 / 48；后续合流可暂保留本票功能分支以维持根正在协调的固定 DPI 包对象。

