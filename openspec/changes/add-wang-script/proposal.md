## Why
日常文件处理、管道和短表达式不应要求新建项目或手写入口。脚本必须与正常程序共享检查和模块策略，不能经 shell 拼接执行。

## What Changes
新增 wang script 的内联、文件、标准输入、参数、纯检查和机器诊断入口；仅入口脚本允许直接书写语句，保留正常模块的语法。提供真实工具脚本与可复跑用例。

## Capabilities

### Modified Capabilities
- `language-core`：脚本模式的入口与语句结束。
- `tooling-lsp`：CLI 参数、诊断、运行与模块策略。

## Impact
公共契约 parser.rs 新增独立脚本路径；checker.rs 保留 any 返回值的具体计算类型，影响解释器、类型检查、脚本和 AOT 车道。formatter 仅按 *.script.wang 文件名选择新入口，编辑器语义服务、AOT、Wasm 仍按普通模块解析。loader 与 driver 共用模块检查，CLI 独立命令。不修改子仓库或发布。
