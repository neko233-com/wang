## ADDED Requirements

### Requirement: B10-binary-package — 内置二进制编解码
Wang MUST 提供不依赖外部库的 binary 包，在 byte[] 的指定偏移读写 1 到 8 字节大小端整数，支持有符号二补码与 int64 可表示的无符号值。写入须在修改前检查范围，拒绝越界、非法宽度和溢出。Crypto.HexEncode 支持 string、byte[] 和 memview，不能先把任意字节解码成文本。

#### Scenario: 非对齐字段和符号位
- **WHEN** 在非零偏移写入三字节小端和八字节有符号大端字段，或将带 NUL 及非 UTF-8 的子视图编码成十六进制
- **THEN** 字节序、符号及窗口外内容与独立已知向量一致，错误宽度和值不能被截断。

### Requirement: B11-native-bytes — 字节缓冲和 TCP 窗口 [partial]
在 B7 和 Linux hosted 条款指定的平台，Cranelift MUST 支持字节字面量、固定缓冲、拷贝切片、共享子视图、UTF-8 严格转换和 TCP 字节窗口收发。发送循环写完，TCP 接收只写指定区间，返回本次实际字节数。

#### Scenario: 二进制传输
- **WHEN** 切片与子视图分别被写入，或 TCP 收到含零字节的帧
- **THEN** 只有共享视图穿透原缓冲区，字节传输不经文本解码，边界错误必须失败。

### Requirement: B12-byte-annotation — 缓冲区类型标注
宿主解析器 MUST 在类型位置将未限定的 `byte[]` 与 `bytes` 解析为同一缓冲类型。不得将 `[byte]` 一般数组改为缓冲，不扩展到任意 `T[]`，也不得吞掉非空索引表达式。

#### Scenario: 类型位置与索引
- **WHEN** 参数和返回值混用两种缓冲标注，并读取缓冲下标
- **THEN** 两种标注共享存储、反射名均为 `byte[]`，普通数组和索引行为保持原样。
