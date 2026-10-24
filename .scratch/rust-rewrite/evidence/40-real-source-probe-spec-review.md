# Ticket 40 real-source probe — Spec PASS, 0 findings

固定外部包 `ticket40-real-source-probe`，EXE SHA256 `FF8CBAE1C54992F6368F9C706EC4CA4E445449FAD5DEF45EEB55B2CD56ECE31B`（5,002,240 bytes）。独立核 main.rs `904CA2EB3E1C9BBF5CFAEEAE4435B47D8E92DB5461D37759F0DEEA4DEAE7B4C1`、runner `9749730EAC15B61236C4489BC08A1731E6D73B2AAC85C7BEECE895C99F5479AA`、Cargo.lock `723A3645CBD233CE09B299821052A872940A2E917B50D1CF7A6BB50E2640219A`，均与BUILD-RECEIPT一致。path依赖树clean HEAD=`114d164cdd0e5312e696e767cb06808c53c7941f`；独立git比较确认对审定 `c15ce9f0d8d39ca93601d2a16dfbdcd028805da9` 的src/tests/examples/Cargo/lock/build/manifest无diff。未读Standards报告，未运行脚本、EXE、测试或联网/native/UI。

- `src/main.rs:6–13` 无显式opt-in时在任何worker/目录创建前返回；root必须absolute且不存在，create_dir亦拒绝既有目录。实际受审runner:3–5默认不启进程，:12–17固定选择外部notes新目录，不输入旧数据库/AppData，不做清理或覆盖旧数据。直接CLI的新root由协调者按README:5选择。
- main:14–21仅用原基准v4第五/v6第一rawGitHub两URL，调用已审GeoUpdateManager::with_sources及一次request_update；没有tick、镜像列表、重试循环或在线逐IP API。生产下载client继续显式空proxy Direct、官方TLS校验、128MiB及60/300秒预算、staging→Xdb全校验→rename；未另造下载器。main:22–27附加660秒失败上限并shutdown。
- main:30–48保留每族phase/available/source/attempt/error，仅两族Updated且各一次attempt才成功；安装后再次执行Xdb family校验，并记录byte数及离线public-IP lookup原结果。runner:18–35保存实际exit、原日志、每个实际文件bytes/SHA和来源；部分失败不改写成功，也不删除现场。lookup结果是独立打印事实，exit0代表本次两族下载/格式可读条件，不单独证明任意IP地域内容正确。

此静态PASS说明本包符合40首次获取/真实数据兼容的窄补证设计，**没有证明真实来源已可达、DB已下载或lookup成功**；没有新增运行授权。仅允许未来协调按该冻结runner的一次来源对，不扩成九镜像探测、测速或GUI/服务操作。
