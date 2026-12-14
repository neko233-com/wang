## Why

让业务协议用 Wang 直接处理二进制数据，避免每增加一个协议就再写一套 Rust、C 和 C++ 编解码器。

## What Changes

扩展 binary，提供纯 Wang 的 framing，迁移 server 的帧和参数逻辑并保留原 Sys 入口。不改正式编译器及宿主线程模型。

## Capabilities

### New Capabilities
- `stdlib-framing`: 按需长度前缀与分块读取。

### Modified Capabilities
- `stdlib-bytes`: 全宽整数、重叠拷贝、变长整数。
- `stdlib-server`: Wang 实现协议层。

## Impact

内置包、受限工程传递依赖、Windows / Linux 的符号核对、业务示例及文档。
