## Why

现有 yamlconfig.parse 把 +42 转为整数 42，把 4.20 转为浮点数。原始符号和小数位已无法从结果可靠恢复。order_report 明确要求价格及超出有符号 64 位的数量加引号，不应修改该约定或默认读取行为。需要直接从外部配置导出精确数字文本、再自行核对字段的调用者应有显式入口。

## What Changes

新增按原始文档与行标量数受限的 parse_number_text，将数字直接写成 JSON 字符串。输入超限时不发布部分树，允许调用方按需以新限额重试。

## Impact

仅改 yamlconfig.wang、其内置包用例、docs/yamlconfig.md、stdlib-serialization 规范及本条变更。默认 parse、正式 Yaml/Json/Json.Order、订单示例和原生运行时不变。
