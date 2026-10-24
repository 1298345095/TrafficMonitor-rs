# 37专属合流与正式验收复核（2026-10-23）

从clean integration `0409071cff6f8f799d15ff0da64b8b17b64a9557`，以 `git merge --ff-only a82ca1e0a814bc79d1d9c6aa0eed3e05dd0ab687` 合入最终作者提交，无冲突。final含精确root；与固定受测 / 两轴审查 `7c2d4a0e45992a592dd0abf77fdde02bfbc639df` 比较，后续只有tracker/evidence文档变化，src、Cargo、tests、examples及build.rs零差异。

按 [artifacts.json](37-process-signatures/artifacts.json) 逐项核对外部notes原件：**8个EXE/PDB** 的size/SHA256、**10个source blobs** 的Git对象、**18份raw日志** 与 **2份独立审查原件** 的size/SHA256全部一致。repo脱敏副本仅去宿主工作树/target路径及volume/file-ID行，raw仍在外部保留。

清单的 `redacted_sha256/redacted_bytes` 指CRLF工作副本：空fmt日志与Git blob直接一致，其余 **17份** Git保存的LF日志经纯LF→CRLF重建后逐字节匹配清单SHA/size。这里明确验证的是换行规范化后的内容等价，不声称LF blob的原始SHA等于CRLF副本SHA；没有改写raw或为消除该差异修改清单。

重汇同源码全目标原始日志为 **68 suites，244 passed / 0 failed / 5 ignored**；5 ignored为既有3加37的2个需另协调native fixture。相同冻结源码下已显式运行该2个native fixture，**2 passed / 0 failed / 0 ignored**，实测embedded/CAT、Microsoft / Google、unsigned/invalid/unavailable和修改/替换/删除缓存失效。两轴均PASS / 0，严格all-target Clippy及fmt冻结日志成功；合流后fmt与工作树diff check通过。没有重跑suite/build/native或启动样本。

独立[原六AC闭票审计](11-13-37-closure-audit.md)无缺项；11现已按v2真实DPI及原有证据完成，所以本票合入后依六项证据resolve。原作者文档中的held/未关闭为当时历史，不再当作额外AC。原Blocked by、Status标签保留。

边界：37生产列 / cache / native样本在该源码的私有非输入桌面及受控离线环境验证；私有WM_DPICHANGED不是实际OS缩放。v2四张实际PNG目标源码为121，不冒称包含37新列。未测current-desktop37日常像素、在线吊销或真实服务端到端的范围继续保留；不额外发明票文没有的门槛，后续整体48仍未完成。
