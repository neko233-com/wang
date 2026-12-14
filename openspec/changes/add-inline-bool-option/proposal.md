## Why

Wang 不能表示类型安全的缺失值。现有弱引用升级和非阻塞通道接口等用 Void、零句柄或 any 表达缺失，不能当成非空强引用或一套通用 Optional 契约。

## What Changes

- 最小第一类 `Option<bool>`：显式构造缺失与两种布尔载荷，作为普通同步 Wang 函数的局部值及参数/返回值。
- 沿用 match 语法，支持穷尽的 `Option.None()` / `Option.Some(value)` 模式和分支内只读载荷。
- 解释器与 Cranelift 内联保存同一判别位和载荷位；不分配堆对象、不调用宿主运行时。

## Capabilities

### Modified Capabilities

- `language-core`: 受限的第一类 `Option<bool>`。

## Impact

不升级 weak/Channel，不加入 Result、隐式空值或默认局部初始化，不改变 C ABI、容器布局、热更新或语言版本。在未覆盖的持久、擦除、跨线程及 FFI 位置普通检查明确拒绝。
