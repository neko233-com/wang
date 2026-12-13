## Why
Wang 库需要根据实体字段和注解构建映射。原生后端缺少同等查询能力，且裁剪不能因只读反射保留整套代码。

## What Changes
为原生后端加入共同的查询投影，补全八种只读操作和裁剪证据。沿用解释器语义，不引入新语法、业务库或全局动态注册表。

## Capabilities
### Modified Capabilities
- `annotations-reflection`: 静态、动态、混合参数。
- `module-trimming`: 元数据投影与显式裁剪冲突。

## Impact
消费 wang-core 现有检查器快照；Cranelift 的运行时表和清单与 wang2cpp 的代码生成分别维护，查询规则共享。
