# Ticket 40 real HTTP-proxy probe — Spec PASS, 0 findings

固定外部包 `ticket40-real-source-http-probe`。实核EXE SHA256 `48624BC980A11ACE3AC5A6D99B3E8288E0BA4B11DC0AAFFB28CE679FB4B01D71`（5,000,192 bytes）、Rust `93EFA72882FB4A773EECFA584B77821AB3E9D5590DE3A106F3153ACB6206FD0A`、runner `E91B2FF61860065B55619BFA0C052F019E9DCB3A5826CFDCA003BB8AE09C4128`，连同Cargo.lock/ENGINE-INPUTS hash均与BUILD-RECEIPT匹配。仅静态审查/离线hash，未读Standards报告，未执行脚本/EXE或联网/native/UI/服务。

- 相对原Direct probe，main.rs仅改opt-in字面、模式标签和显式 `http://127.0.0.1:7891` 配置（:7–8、18–19）。仍是固定官方rawGitHub v4第五/v6第一，各一URL；一次request_update、无tick/镜像/自动重试。继续复用生产client/parser/install、TLS校验、128MiB与60/300秒，660秒附加失败上限、离线public-IP lookup及分族真实状态不变。
- runner:3–5在默认分支先返回，连registry亦不读。显式opt-in后:9–21只读当前用户Internet Settings的enabled/server，核credential-free、HTTP、loopback7891且规范authority与冻结127.0.0.1 URI完全一致；不符即在进程/目录创建前失败。未写系统设置、扫描代理或引入直连旁路。:25–30只用外部notes全新root；:38–48如实记录proxy模式、exit/log、来源及实际文件bytes/hash，保留部分失败现场。
- path依赖clean HEAD=`bc79b2b8d9a7158e4dea5e497b0a03706b636fd1`。ENGINE-INPUTS列明15个对象独立核与c15及bc79均相等；runtime/test/build路径对c15唯一差异确为 `src/process_actions/native.rs`。该38分支不在probe调用链，本报告不重审或谎称全src等同c15。外部Cargo.lock相对原probe仅包名改变，依赖版本/checksum保持。

原Direct失败包和记录未改写；本新case是显式HTTP代理下的真实TLS首取补证，不能将先前connect timeout推断为URL不存在，也不能把本静态PASS当作下载已成功。此结论仅适用于冻结的一次来源对，无运行、UAC或GUI授权扩大；未来执行由root协调。
