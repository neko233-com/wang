## Why
业务 App 需要读取嵌套配置。用 Wang 实现可单独导入的配置库，避免依赖特定后端的 YAML 解析器。
## What Changes
新增 yamlconfig 内置包、真实消费示例和回归用例，保留宿主正式 YAML 接口。
## Capabilities
### Modified Capabilities
- stdlib-serialization: Wang 单文档解析

## Impact
内置包、注册清单、文档和应用用例。
