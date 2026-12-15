## Why

现有字节偏移测试只比较 VM 与 Win64，对同一输入还需排除三端共同误用字节索引、隐式合并字素或修改已发布的字符串。旧测试的两个运行入口也没有进程树期限。

## What Changes

集中核对独立预期、源码、无外部源文件的 ABI 2 归档及默认 Win64 PE。保留八组原始非法输入及快照输出，增加完整标量、窗口、别名和拒绝用例。不增加字符 API，不调整运行时或 ABI。

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `language-core`: 固定现有字符串与字节间的单位和复制约定，引用 stdlib-bytes 的严格解码约定。

## Impact

涉及 CLI 集成测试 `utf8_byte_offsets`、单份 Wang 输入、语言规范和标准库说明。不改变构建产物、缓存或任何生产入口。
