## Why

每个需要数值的调用方都在手工组合 `get_bits/set_bits` 与两个 Math 位转换。直接把转换放进 `soa` 会使只处理原始数据的禁用 Math 配置也无法加载该包。把浮点数数值转换为整数又不是位转换。

## What Changes

- 新增按需导入的官方 Wang 包 `soa_float`，以具名函数和显式扩展读写原有 `soa.Float32Column`。
- 不修改 `soa`、`binary_float`、既有模块授权或 ABI。保留原始 NaN 负载的代码无需迁移。

## Capabilities

### Modified Capabilities

- `soa`：固定 binary32 列的可选数值访问与独立授权。

## Impact

只增加一个内建包注册项及一个 partial 清单项，配套 Wang 模块、测试、授权样例、文档和规范。内建包优先于同名外部包，新名字 `soa_float` 因而会占用此导入名。未显式导入时不会为原列加载新包。此项不调整普通数组、List、存储布局或分配统计。
