## Context
正式 Yaml.Parse 仍有比配置子集更大的范围，不能用子集替换。
## Decisions
Wang 扫描行、识别引号和注释，用显式容器栈和深度上限构建 JSON。复用已有 Json 原语，无新语法或运行时依赖。
## Risks
覆盖范围不含完整 YAML。错误输入、跨平台及实际产物需在集中验收复核。
