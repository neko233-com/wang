## Why

顶点纹理坐标等字段经常按两个字节存储。现有 binary_float 只处理四和八字节，截去 binary32 低位无法换算指数、处理次正规值或正确舍入。

## What Changes

- 在 binary_float 增加六个以 float32 交换 binary16 的大小端读、写、可重试写入口。
- 以顶点 UV 示例和独立格式参考验证 VM、归档和原生。不是新标量类型、运算、GPU 接口或宿主依赖。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `stdlib-bytes`：增加半精度字段的数值、字节和失败契约。

## Impact

只改既有 binary_float 的 Wang 源、同名测试、示例和字节规范、文档。不调整现有字段、包注册、布局、ABI、权限或依赖。无需迁移。
