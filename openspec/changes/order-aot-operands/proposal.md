## Why
C++17 普通实参不保证左到右，复合赋值在不同后端也可能错写目标。

## What Changes
统一二元表达式、复合赋值与导入全局的求值语义。

## Capabilities
### Modified Capabilities
- `aot-wang2cpp`: 统一二元表达式、复合赋值与导入全局的求值语义。

## Impact
C++ 用顺序初始化的双值结构捕获快照，保留布尔短路。Cranelift 先按 VM 规则算出写入值，再定位字段或下标。跨模块全局按检查器解析的槽处理，不生成别名对象。
