## Context

`soa.Float32Column` 是持有固定小端字节缓冲的 class。全模块检查会验证未调用函数中的 Math 引用；编译器嵌入源不代表已授权某个 import。

## Goals / Non-Goals

- 直接读写现有列，保留原行号、长度和边界检查。宿主 API、编译器新语法和运行时改造均不在范围。
- 不以有效字节数替代堆容量、对象头或实际分配。无百万行重测、普通数组特化、通用装箱结论或其他平台声明。

## Decisions

- 使用 `@extension("get")` 和 `@extension("set")` 标记公开自由函数。只有直接导入者可见这两个扩展；按包限定的 read/write 不依赖扩展重载选择。别名不会授权原包或 Math。
- read 读取一个受检 uint32 后调 `Math.Float32FromBits`，write 将 float32 交给 `Math.Float32ToBits` 后调用原始写入。每个操作仍只访问一行，不先做另一套偏移计算。读取不改写 NaN 源；数值写入规范化，原始复制仍走位接口。
- `tests/fixtures/soa-float-policy` 故意让调用方不直接调用 Math，借此将禁用诊断定位到新包。模板只在隔离目录生效。测试文件的 `main` 和三个 `@test` 调用同一组断言。

## Risks / Trade-offs

- 已有同名外部包需迁移到独立导入名。扩展冲突按现有解析规则处理，可改用具名函数。
- 启用前须确认本地 Windows 的 VM、无源归档、自链接 PE、策略与清单。可独立撤回新包和注册项；已有原始列及权限无需迁移。
