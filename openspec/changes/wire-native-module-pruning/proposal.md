## Why
现有 M4 已规定裁剪，但源码中 CLI 拒绝 --prune 且 AOT 忽略 Build.pruned_modules。门禁失败 5 项。

## What Changes
串联 CLI、构建策略、原生可达性与全局数据发射，补产物验证。

## Capabilities

### Modified Capabilities
- module-gating: 明确显式裁剪的失败边界。
- module-trimming: 修复 Linux hosted 链接整份运行时导致未使用的 Win32 引用阻断构建。
- stdlib-bytes: 隔离字节操作内部的 Windows 文件系统分派依赖。

## Impact
命令行与原生生成器，演示更新为现行命名；不改编辑器语法、运行时 ABI 或 VM 布局。
