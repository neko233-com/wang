## Why

已有 soa.Int32Table 能存地图顶点，但没有点选和线段判定。对全域 int32 坐标直接相减会溢出，转为浮点再求叉积可能吞掉近共线点的方向。

## What Changes

- 增加纯 Wang hit2d，在原表上做整数方向、闭线段相交和受顶点预算约束的奇偶点选。
- 增加可运行的地图区域选取、极值测试和独立整数/有理数对照。
- **BREAKING**：新增内置包名 hit2d。已有同名外部依赖需改键并更新导入和限定名。

## Capabilities

### New Capabilities

- `stdlib-hit2d`：全域整数二维几何判定与按列读取的点选。

### Modified Capabilities

无。

## Impact

复用 soa；不改现有表、宿主、渲染或语言 ABI。登记源码和库目录，按模块导入。
