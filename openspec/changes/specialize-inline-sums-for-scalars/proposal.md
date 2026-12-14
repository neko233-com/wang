## Why

现有内联 `Option<bool>` 与 `Result<int32,int32>` 已验证，但类型、虚拟机及原生端仅识别两个具体固定特例。需要一种统一且可检查的标量载荷特化，而不是为每个类型继续增加独立表示。

## What Changes

- 使用一个 checked inline sum layout 表示 `Option<P>` 与 `Result<P,E>`，限制载荷为 bool 与有符号/无符号 8、16、32 位整数。
- 判别位位于最大载荷宽度上方；匹配以所选臂的确切类型零扩展或符号扩展。既有 Bool Option 和 Int32 Result 编码不变。
- 显式类型上下文确定构造器特化；保留原有无上下文默认。沿用穷尽校验与不遮蔽规则。

## Capabilities

### Modified Capabilities

- `language-core`: 统一的有限标量 Option/Result 特化。

## Impact

仍是一个无装箱的内部 native I64 槽；不改变 C/宿主 ABI、容器、跨线程或非标量所有权，不引入 Result 传播语法。
