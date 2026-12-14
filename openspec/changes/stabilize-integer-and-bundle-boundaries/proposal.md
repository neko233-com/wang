## Why

Windows x64 上 56,047 个通过用例没有覆盖 int64 最小值除以 -1。VM 正常返回，两个原生后端都异常退出。Rust 并行测试还复现 app.exe 和 app.bin 打包串写。

## What Changes

- 明确已有 int/int64 表达式的边界行为，在两个原生后端加入回归。
- VM 包改为同目录独占暂存，失败时不覆盖旧文件。

## Capabilities

### Modified Capabilities

- aot-wang2cpp: 有符号整数与 VM 一致。
- wanglib-packaging: 隔离并发构建的暂存文件。
- stdlib-sync: 修复全仓复测暴露的屏障丢失唤醒与跨轮次误放行。

## Impact

W2 后端、VM 打包及验证脚本。无语法、ABI、依赖、编辑器协议或发布流程变更。
