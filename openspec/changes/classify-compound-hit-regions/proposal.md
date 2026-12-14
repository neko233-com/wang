## Why

地图里一片可选地面可以包含不能点击的内院。把几段顶点首尾相接后交给单轮廓算法会凭空增加边，单独点选外圈又会忽略院子。需要明确的多环规则，不能改变现有单轮廓行为。

## What Changes

- 在纯 Wang 包 `hit2d` 新增 `locate_rings`，按每环的顶点数独立闭合，在既有 SoA 表上做精确奇偶判定。
- 在原地图示例中增加带内院的房间，保留旧输出和旧接口。不引入拓扑布尔运算、物理引擎、图形依赖或原生原语。

## Capabilities

### Modified Capabilities

- `stdlib-hit2d`：为同一窗口里连续存储的多个环增加校验顺序与分类约定。

## Impact

仅改 `crates/wang-core/stdlib/hit2d.wang`、同目录的 `tests/hit2d.test.wang`、`docs/hit2d.md`、`examples/select_region.wang`、`openspec/specs/stdlib-hit2d/spec.md` 和本变更目录。沿用现有包名、依赖、表布局和 ABI；旧调用方无需迁移。
