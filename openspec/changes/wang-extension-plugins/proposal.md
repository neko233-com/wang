## Why
通过普通依赖给现有类型增加方法，不让间接依赖悄悄改变调用解析。

## What Changes
新增 @extension、extension 模板和显式 native 支持。

## Capabilities
### Modified Capabilities
- `extensions`: 新增 @extension、extension 模板和显式 native 支持。

## Impact
签名阶段建立方法名索引，直接导入控制插件可见性。checker 选出真实函数，VM / Cranelift 共用 Res::Extension；归档由同一检查器重建，不加载编译器 DLL，不改变语法解析器。
