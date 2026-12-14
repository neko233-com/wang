## Why

现有 fs.join 遇到绝对路径会替换前缀，且依赖进程沙箱和宿主路径约定。资源包清单在访问磁盘前需要能独立核对每个相对键，拒绝越过包根、盘符或设备别名，不把逻辑键误当成本机绝对路径。

## What Changes

在已有 fs 包中新增 virtual_path 和 resolve_virtual，统一资源键的分隔符、回退边界、歧义名称与字节上限，保留所有原有文件 API 行为。

## Impact

仅涉及 fs.wang、tests/fs/virtual_path.test.wang、docs/fs.md、stdlib-fs 规范和本变更。没有新增依赖、原语或权限。此项不接入宿主 VFS，也不改变文件打开、符号链接、读写、调度或沙箱实现。
