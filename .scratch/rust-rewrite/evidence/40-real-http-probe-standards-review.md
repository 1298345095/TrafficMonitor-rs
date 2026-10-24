# Ticket40 explicit HTTP probe — Standards

**PASS：0 项发现。** 独立静态 delta 审查；未读取 Spec 报告，未执行 probe、runner、测试、网络或 native/UI 操作。

固定身份：engine `c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`，实际依赖 HEAD `bc79b2b8d9a7158e4dea5e497b0a03706b636fd1`（干净）。已被动核对：

- EXE SHA-256 `48624BC980A11ACE3AC5A6D99B3E8288E0BA4B11DC0AAFFB28CE679FB4B01D71`
- Rust SHA-256 `93EFA72882FB4A773EECFA584B77821AB3E9D5590DE3A106F3153ACB6206FD0A`
- runner SHA-256 `E91B2FF61860065B55619BFA0C052F019E9DCB3A5826CFDCA003BB8AE09C4128`
- lock SHA-256 `62053914B7F8A98C2604A5736BDA62132F3A3BAB6C0AF1338D3CFA6D39689E3E`；ENGINE-INPUTS SHA-256 `F1332A235CA00D60925C9ABDF78B35C3018A03937CE00208BC425B2DEB41CB5F`。

`src/main.rs:7–21` 相对原 Direct 仅改变 opt-in 拼写、模式说明和显式代理。默认提前返回；仍采用新绝对根、原两条 official URL、一次 request_update，无 tick/retry/mirror，保留既有 TLS、大小和时间限制及失败状态输出。没有新增生命周期或 FFI 边界。

`run-official-http-once.ps1:2–30` 保持 Stop、单独参数传递、EXE 哈希及 fresh owned root；新增注册表检查仅取 ProxyEnable/ProxyServer。URI 校验拒绝 userinfo、非 HTTP、非 loopback、错误端口或额外路径/query/fragment，并与冻结端点完全比较；记录只含通过校验的无凭据 URI。默认分支在设置读取和进程创建前退出。正常失败仍保存日志、安装文件哈希和 UTF-8 JSON，并传播退出码。

ENGINE-INPUTS 的 15 个对象均与 c15/实际 HEAD 匹配；生产 src/tests/Cargo/build 比较仅出现登记的独立 native.rs 差异，其 blob 匹配 fc49。独立 lock 的全部 72 个依赖包元数据与 Direct 相同，无升级；旧 Direct EXE 固定哈希仍一致。

按现行 AGENTS/domain 约束及 Fowler 判断，未发现可操作规则或 smell 问题；未扩大为发行验证或运行授权。
