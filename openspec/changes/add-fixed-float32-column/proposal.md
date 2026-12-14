## Why

SoA 有 int32 连续列，没有可按位写入 binary32 的定长负载。把 1.5 用普通 `as uint32` 转成整数得到 1，而不是 IEEE-754 位型，不能作为浮点编码。

## What Changes

- 在 Wang 标准库添加固定行数的 `soa.float32_column(rows)`，每行一份小端 binary32 的 4 字节负载。
- `get_bits/set_bits` 原样操作 uint32 位型，包括 NaN、符号零和任何原始负载；不经过数值转换。
- 校验表的总负载大小和行下标，保留现有 int32 列及通用数组布局。

## Capabilities

### Modified Capabilities

- `soa`: 新增按 4 字节步长的固定 binary32 原始列。

## Impact

源码层使用 Bytes.New 和既有 binary 读写；不新增后端 ABI、语法、指针暴露或常规数组特化。本切片不提供 float32 数值到位型的转换。
