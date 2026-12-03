# 以三个 Cargo package 固定桌面与服务的依赖方向

用户要求从 5bc0909 直接拆 workspace，并讨论了多个 crate 的组织方式。采用 desktop → core ← service：共享采样模型、采集引擎、网卡枚举、协议和诊断归 core，桌面控制器与本地化展示归 desktop，SCM 生命周期与服务 watchdog 归 service；这样两端均不依赖另一端的程序实现。

服务包由 `collector` 改名为 `service`，目录为 `crates/service`，包名与可执行文件名统一为 `traffic-monitor-service`。这个名称表达服务宿主的职责；`collector` 继续用于 core 内的采集器实现。

此前考虑并验证过单包 desktop feature 隔离，也考虑过桌面依赖同时提供 lib/bin 的采集包。三个 package 将真实共享能力单独表达，减少条件编译并允许编译器检查依赖方向；代价是跨包接口、测试位置和打包入口需要调整。暂不将渲染、皮肤和配置等桌面内部模块进一步拆包。

此决定替代 ADR 0009/0010 中“在现有 crate 内”的组织方式，继续保留其职责、投影、原生资源所有权与兼容约束，也继续采用 ADR 0007 的两个产品进程。core 是 Windows 共享实现，不承诺跨平台；它可以包含采集引擎，服务进程负责其启停和生命周期。

三个 package 共用版本、锁文件、构建缓存和诊断格式。构建标识由 core 的一个构建脚本生成，两端通过 core 引用它；正式打包分开构建两个产品，并从两份 Cargo 消息验证同一标识，以避免共享 Windows features 的合并影响服务构建。
