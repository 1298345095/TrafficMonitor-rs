# 三 package workspace

## Notes

按 [spec](spec.md) 从 5bc0909 实施，依赖方向为 desktop → core ← collector。

## Decisions-so-far

- [01-three-packages](issues/01-three-packages.md) 已完成：三个 package、迁移测试、
  统一构建身份与两个产品分开打包。冻结实现 c05cffe；229 项测试、13 项身份检查和
  52 文件 ZIP 校验通过。服务 1,616,384 B，保留动态 CRT。

## Fog

无本次拆分待处理项；未启动产品进行新一轮人工界面验收。
