## Why
标准包需要按项目授权、按需加载。大整数用于无需浮点近似的数值计算，不应增加宿主运行时依赖。

## What Changes
新增纯 Wang bigint。修正内置导入原本绕过策略的行为；显式受限工程须在 allow 中列出实际使用的包。

## Capabilities
### New Capabilities
- stdlib-bigint
### Modified Capabilities
- module-gating

## Impact
Rust 加载器、内存构建、VM、归档、包清单与文档。无新语法。
