## Why
订单测试用 Json.Set 改嵌套字段。wang2cpp 缺少该调用，native 写路径与读路径不一致，直接引用子树还会产生别名和环。

## What Changes
对齐正式 json 的根替换、别名、读写快照与方法入口，限制单次路径写入导致的递归和稀疏数组分配。保留有序 JSON 独立模型。

## Capabilities
### Modified Capabilities
- stdlib-serialization: 可变根和子树值语义。

## Impact
解释器与两个原生运行时，原生调用发射、文档及回归。超限 Set 现在报错。无新增上层库或外部依赖。
