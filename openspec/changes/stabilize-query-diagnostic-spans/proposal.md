## Why

F5 的版本化查询已能返回整份结构化诊断，但位置仅有展示列，调用方不能按原始源码字节准确截取；诊断顺序可能由类型检查阶段的符号遍历顺序决定。

## What Changes

- `wang check/layout/symbols/ir --json` 返回的每条诊断补充可为空的 UTF-8 字节区间。
- 版本化查询的诊断按显示路径和位置排序，同位诊断有确定的比较规则。
- 保留已有版本标识、字段、退出码和旧 `--error-format json` 输出。

## Capabilities

### Modified Capabilities

- `foundation`: 稳定单文档查询诊断的顺序及源码定位。

## Impact

只改变 CLI 查询错误文档的包装，不改变语言语义、核心诊断格式、stderr JSON Lines、运行时或编译后端。
