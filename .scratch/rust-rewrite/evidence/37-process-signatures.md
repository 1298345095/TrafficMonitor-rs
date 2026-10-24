# 37：离线进程签名分类（实施与最终验收）

2026-10-23最终状态：11依原AC完成后，审查 / 受测源码最终提交 `a82ca1e0` 已由merger合入并核产物身份，[原六AC审计](11-13-37-closure-audit.md)无缺项，37现resolved。逐项Answer及[合流核对](37-merger-review.md)保留private/native范围；下述开工held / 23-of-48为历史，不将121真实PNG改称37新增列当前桌面像素。

本票按用户允许在 11 人工条件未完时先行编码的例外实施。`Progress` 为 `in-progress`；11 / 37 的正式 closure、原 `Blocked by` 和 23 / 48 resolved 均保持不变。基线为 `49d10640`，独立分支为 `codex/ticket37-signatures`，认领提交为 `f0ae20dd`。

## 已实施的行为与边界

- 详情表增加“离线签名分类 / 发布者”，区分待定、有效微软、其他有效发布者、未签名、签名无效和无法验证。微软名称规则仅用于已成功验证的实际签名者展示，不是路径猜测或微软白名单。
- 复用 13 的 lifetime-checked `ProcessConnections.path`；请求和回写同时关联完整进程身份与路径。折叠行收集全组成员，混合或未全确认不以首个成员冒充全组。
- 窗口只传递 owned 请求并轮询结果；单 worker 承担文件读取及信任验证。请求 / 回包通道各限 16、当前目标与文件结果缓存各限 512。未观察成员优先，防止固定排序的前部行反复复查而饿死后部行；窗口关闭不 join native 调用。
- 路径的文件 ID / volume、size、last-write / change-time 为缓存失效信号；验证前后和重新打开路径时复核。重复查看先读取版本；同版本信任结果最多缓存 60 秒，目标每 3 秒具备复查资格，实际执行由有界后台队列调度。元数据不声称是密码学内容身份，路径签名也不声称测量了运行内存映像。
- `WinVerifyTrust` 只有精确 LONG 0 产生 Verified；失败及成功都以 RAII 执行 CLOSE。内嵌多签名使用具体 index 并核对 verified index；发布者从成功 state 的 signer chain 复制，未拿到发布者时明确无法验证。
- CAT 使用本地 SHA256 / SHA1 catalog admin、从相同读 handle 计算的 member hash/tag，以及 `WINTRUST_CATALOG_INFO` 的 catalog、member path/handle/hash、匹配 `hCatAdmin` 真正执行 `WTD_CHOICE_CATALOG` 验证；不把找到 CAT 或其名称当作验证成功。
- 两条验证路径固定 `WTD_UI_NONE`、`WTD_REVOKE_NONE`、`WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE`，无交互 HWND；离线结果不声称在线吊销信息新鲜性。无服务、插件 ABI、证书存储、执行拦截或信任框架扩展。
- 复用既有 run log，完成状态变化去重且有界记录 operation / 类别 / native status / pid / birth；不会逐帧重复输出。桌面接线仅在创建详情窗口后附加同一个日志拥有者。

## 已运行证据（待最终冻结及独立复核）

原始日志保存于独立外部 notes 目录；下表仅列公开样本类别及结果，不放入用户路径、原始 file ID 或宿主日志。

| 样本 | 实际结果 |
| --- | --- |
| 本次未签名 test EXE | Unsigned；已完成本地 CAT 查找 |
| 明确缺失的 fixture 路径 | Unavailable / open file / Win32 2 |
| Windows kernel32 / ntdll | Verified / Microsoft Windows / embedded / native 0 |
| Windows notepad / Windows PowerShell | Verified / Microsoft Windows / CAT member / native 0 |
| 已安装的 Chrome | Verified / Google LLC / embedded / native 0 |
| kernel32 复制件，首节 raw byte 改动 | Invalid / embedded trust / `0x80096010` |
| 在同路径替换为完整已签复制件 | 恢复 Verified / Microsoft Windows |
| 删除复制件 | Unavailable / open file / Win32 2，未沿用旧 Verified |

已完成的 red → green：

- 非阻塞 Pending 及 PID birth 变化后的旧回包隔离。
- 未签名与无法打开文件分开。
- 折叠同名组的混合 / 未全确认显示。
- 有界队列后部成员最终得到观察，不被前部复查永久饿死。
- 私有非输入桌面真实详情窗：混合签名列更新不改变累计流量；新增列 144 DPI 宽度从错误 320 到正确 480。
- 既有 run log 的错误事件从缺少接线到仅一次 `open_file` / status 2；随后多次刷新不重复输出。

私有桌面 fixture 从未调用 SwitchDesktop，也不操作当前 GUI。私有 `WM_DPICHANGED` 仅验证控件宽度，不能代替 03 / 11 的真实系统 DPI 条件。fixture 沿用默认 disabled 的既有 controller，可能进行只读 SCM 状态查询；根已明确这属于允许的只读范围。没有 SCM 写操作、服务启停 / 管理、collection 请求或 ETW 采集，也未对用户进程执行结束、属性面板、样本执行、CPU 采样或主动负载操作；原签名样本只读，复制件仅在自有临时目录修改。

## 最终冻结、检查与独立复核

功能提交 `2494209` 合入集成 `6074886` 后，固定源码为 `7c2d4a0e45992a592dd0abf77fdde02bfbc639df`。该源码完成：

- fmt check 与 strict `cargo clippy --all-targets -- -D warnings` 通过。
- `cargo test --all-targets`：**244 passed / 0 failed / 5 ignored**。5 个 ignored 为既有 3 个专用探针加本票 2 个需另行协调的 native 样本 fixture；未显式运行既有探针或 CPU load。
- 在相同固定源码显式运行本票 2 个受控 native fixture：**2 passed / 0 failed**，覆盖上述公开本地样本、篡改 / 替换 / 删除及 file ID / write / change-time 的原始观察。
- [规格独立审查原件](37-process-signatures/ticket37-spec-review.md)：PASS / 0 项；[规范及 FFI 独立审查原件](37-process-signatures/ticket37-standards-review.md)：PASS / 0 项。审查均固定在 `6074886...7c2d4a0`，未将静态审查代替运行证据。

[产物与证据身份](37-process-signatures/artifacts.json) 记录 4 份 EXE / 4 份对应 PDB、5 个公开签名样本的 SHA256 / 大小、受测 source blobs、两份原始审查报告及 18 份日志。EXE / PDB 另存于外部 notes 的 `ticket37-freeze-7c2d4a0/`；原始日志仍在外部 notes，repo 日志副本移除宿主工作树 / target 路径和 volume / file ID 行，原件与脱敏副本分别保留 SHA256。公开样本 SHA 在最终 gate 后读取，不冒称日志没有记录的在线吊销状态或内存映像测量。

此后的集成 `0409071cff6f8f799d15ff0da64b8b17b64a9557` 仅更新 DPI / 27 文档；本分支合入该 tip 后，以 source blob / diff 确认 Cargo、源码、测试和构建脚本与已测试 / 审查的 `7c2d4a0` 相同，未为文档尾部重复运行测试。UI 的真实日常使用、11 未完成人工项和本票正式 closure 均未完成；没有因此勾选全部验收或 resolve。

## Primary API 依据

Context7 先查 Windows Rust 文档，随后复核本地固定 windows 0.62.2 绑定以及 Microsoft 官方行为说明：

- [WinVerifyTrust 的 LONG 返回值](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust)
- [离线 provider flags 与 state CLOSE](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data)
- [CAT member 输入及匹配 hCatAdmin](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info)
- [签名 index](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_signature_settings)
- [Microsoft CodeSigning 样例的 state / catalog cursor 生命周期](https://github.com/microsoft/Windows-classic-samples/blob/main/Samples/Security/CodeSigning/cpp/codesigning.cpp)
