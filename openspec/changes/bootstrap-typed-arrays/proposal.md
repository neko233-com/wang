## Why
自举前端不能解析数组实参与 [T] 类型，无法编译 cli、cron、datetime 的实际测试入口。
## What Changes
新增原生数组、类型检查、必要的序列和字符串原语，并在三代门禁复用真实标准库。
## Capabilities
### Modified Capabilities
- selfhost-subset: 从源文件编译带类型的数组和更多内置包。
- aot-wang2cpp: 数组 Join、出栈/移除元素类型、边界错误。
## Impact
涉及自举工具链、宿主两个 AOT 后端、测试门禁和文档；标准库源文件与宿主语法未改动。
