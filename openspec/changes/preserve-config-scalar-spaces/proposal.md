## Why

配置分隔符与注释使用 ASCII 空格和水平制表符，字段裁边却使用会删除 Unicode 空白的通用 `Trim`。因此带不换行空格的键会与普通键合并，原本含额外字符的文本会变成布尔或数字，调用方也拿不到原值。

## What Changes

- 为两个入口统一使用原有分隔字符集合，保留非分隔空白。按原始标量定位列、比较解码键、识别完整值。
- **BREAKING**：依赖隐式去掉非 ASCII 空白的配置将得到不同的键名、值或类型。只作排版的空白请改用 ASCII 空格。
- 保持公开签名、预算顺序、缩进与文档标记语法，以及正式 `Yaml` 和字符串方法本身不变。

## Capabilities

### New Capabilities

无新增包或宿主原语。

### Modified Capabilities

- `stdlib-serialization`: 界定 yamlconfig 单文档子集的分隔空白与字面内容。

## Impact

仅涉及内置 `yamlconfig.wang`、`tests/yamlconfig.test.wang`、`docs/yamlconfig.md`、stdlib-serialization 规范与本变更记录。用原 `examples/order_report` 验证消费，不修改它或清单。
