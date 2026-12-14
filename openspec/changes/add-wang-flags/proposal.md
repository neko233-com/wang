## Why
现有 cli 包负责渲染，os 包提供参数。业务 App 需要独立于两者、可复用且失败不退出的参数解析器。

## What Changes
增加纯 Wang flags 包、约束和回归。用订单报表 App 串起 argv、配置、精确金额和输出文件。

## Capabilities
### New Capabilities
- stdlib-flags: 独立命令行参数解析及消费。

### Modified Capabilities
- stdlib-serialization: 报表校验依赖精确区分 JSON 整数和浮点数；补齐两个原生运行时的类型标签和有符号整数范围。

## Impact
内置库注册、目录、文档、用例和样例工程，以及 native 和 wang2cpp 的 JSON 运行时。无新 CLI 子命令、语法或运行时原语。
