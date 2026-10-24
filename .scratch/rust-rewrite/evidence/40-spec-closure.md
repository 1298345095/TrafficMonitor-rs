# Ticket 40 Spec narrow closure — PASS

固定 `5440fe626247c73ddfcd1a7e70045c765c689632...c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`；merge-base为5440fe6，clean HEAD=c15ce9f。只核本轮修正/新增transport；root/46合入文档不重审。原 `ticket40-spec-review.md` 保留，未读Standards报告，未执行代码、测试、网络、native或UI。

**原两个Spec P2均关闭，本delta无新增具体Spec finding。**

- 40票:22：`src/geolocation/update/worker.rs:110–119` 在原安装窄锁内重新核epoch，rename成功后递增独立committed计数。`update.rs:313–326` 仍按generation过滤可取消进度，但独立Acquire读/消费已提交revision，不随save_settings换代丢弃。既有desktop poll→sync_geolocation→GeoCache.reload路径继续接收该bool。`tests/geolocation_updates_network.rs:488起` 明确等待实际磁盘安装、不先poll，保存enabled不变的新周期后检查通知一次且仅一次；原触发已被真实公共seam覆盖。
- 46票:19/24、40票:19/21：`desktop.rs:2178` 改用统一format模板；English词条在 `src/localization/english.json:10`，保留插入error原文。模板测试覆盖provider花括号作为数据，而非模板解释。
- 40票:21/24：新增 `update/transport.rs:15–39、169–261` 仅在SOCKS下载agent使用私有Connector；复用固定ureq公开TcpConnector关联Out/TransportAdapter与官方Rustls，无自写Transport或新增应用线程/detach。:52–79、180、229–247用同绝对deadline约束TCP及逐次握手读写；没有SOCKS失败后的直连旁路。`proxy.rs:62–78` 分离解码凭据，消除rfind冒号混淆；HTTP、socks5本地DNS、socks5h代理DNS/1080语义保持。删除旧不支持冒号文案与新实现一致，属已证实期限缺陷的必要窄修，无新代理框架/依赖升级。

新增受控测试分别覆盖greeting/auth/connect期限、TLS ClientHello、分离冒号凭据及显式认证失败；这些不能替代外部真实下载验证。证据仍明确仅loopback DB，九个真实来源当前可达性/真实外部DB未测。作者同freeze最终full gate进行中，本PASS不预填其结果，也不冒称运行验收完成。
