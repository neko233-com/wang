## Why
Windows 自链接 PE 以前即使携带 Rust 宿主，也会忽略 WANG_PLUGIN 并执行原生 main，不能替代旧的 Windows 插件消费路径。

## What Changes
接通宿主加载、ABI 拒绝、UTF-8 归档路径和同进程替换。不开启插件时原生入口和依赖保持不变。

## Capabilities
### Modified Capabilities
- aot-plugin-host: Windows x64 自链接播放器。

## Impact
Win32 胶合和本机测试；不改变 Wang 语言、归档格式或 Rust 宿主 ABI。
