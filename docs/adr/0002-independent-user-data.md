# 导入后独立保存用户数据

Rust 版导入原版的配置和历史流量，之后独立保存，不与原版持续共用可写数据。相较于要求用户从头设置或让两个版本共用数据，这一选择保留既有使用习惯和历史记录，也支持试用 Rust 版期间回退原版；重复导入避免重复累计，具体新格式在实现时确定。

迁移范围同时包括 ProcessNetMonitor 的 `settings.json` 与 `history.dat`；导入后使用独立副本并保留原文件。

首版以 ZIP 分发，宿主与插件的数据均在首版导入，并独立保存在桌面用户的 `%LOCALAPPDATA%/TrafficMonitor-rs`。当前原版的迁移来源已核实为 `C:/Users/ctrls/AppData/Roaming/TrafficMonitor`；这里的用户数据位置不等同于后台服务的安装目录或服务账户自身的 AppData。
