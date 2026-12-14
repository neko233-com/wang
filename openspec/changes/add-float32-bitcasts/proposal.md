## Why

IEEE-754 binary32 原始列已有独立存储，但普通 `as` 是数值转换，不能把 float32 表示无损写入该列。增加两个有固定签名的纯转换，避免源码循环、通用容器重新打包和指针暴露。

## What Changes

- `Math.Float32ToBits(float32) -> uint32` 与 `Math.Float32FromBits(uint32) -> float32` 使用精确位解释。
- 符号零、有限数、次正规数和无穷的 binary32 表示保持；数值 NaN 统一为正静默 `0x7fc00000`，任意原始 NaN 位型仍可走 SoA get_bits/set_bits。
- 转换遵守现有 Math 模块权限；SoA 原始列不引入 Math 依赖。

## Capabilities

### Modified Capabilities

- `type-system-generics`: 定义纯、具体类型的 binary32 位解释。

## Impact

改动两个 Math 检查/VM 分派和 Cranelift 标量内建分支；无新 IR、运行时槽、C ABI 或指针。普通数值 cast 与通用数组 ABI 保持不变。
