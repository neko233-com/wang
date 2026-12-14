## Why

原有记录长度、列数及总记录数限制在拆分输入块之后生效。上游块过大时，即使第一行很短也会先分配整块的标量数组。输出一条记录需要在写入前知道完整转义后的长度，而不能截去半行。

## What Changes

新增不改变读取状态的单块预算检查和完整行编码预算；原 feed、parse、encode_row、encode_rows 行为不变。

## Impact

只涉及 csvstream 包源码、测试和直接文档及 stdlib-csvstream 规范。无 Rust、ABI、I/O 或额外包依赖。
