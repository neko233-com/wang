# stdlib-png — 可重现的 RGBA8 导出

## Purpose

为图集预览和离线对照提供有界、可重现的单图 PNG 字节输出。不包含解码、文件访问、任意格式转换、实时渲染或完整压缩器。

## Requirements

### Requirement: PNG1 — 有界 RGBA8 输入和确定长度

`png.encoded_len_rgba8(width, height)` MUST 无需创建像素缓冲即可返回完整 PNG 长度，尺寸无效或文件超 int32 时返回 -1。`png.encode_rgba8(pixels, offset, width, height, stride, max_bytes)` 的 pixels 为 bytes，其他参数为 int32。源是从上到下、从左到右的未预乘 RGBA8，偏移和行距以字节计。

MUST 在分配输出前依次检查预算非负、正尺寸、完整长度可表示、步幅至少 4 × width、源窗口完整、文件不超过预算，无需末行填充，不依赖整数回绕。失败返回 Encoded，ok 为 false、data 为空，code 依次为 invalid_limit、invalid_dimensions、too_large、invalid_stride、invalid_window 或 limit_exceeded。成功时 ok 为 true、code 为空、data 为独立 PNG。不修改或保留输入，可重试。

#### Scenario: 先拒绝再重试

- **WHEN** 两行各两个像素、源行距 10，首偏移 1，总输入长度 19，预算分别为 85 和 86
- **THEN** 第一遍失败且无输出，第二遍成功且恰为 86 字节；删除最后一个有效输入字节则报告 invalid_window。

#### Scenario: 不创建大图即可判界

- **WHEN** 查询高度 1、宽度分别为 536216334 和 536216335 的完整长度，或给编码器传入两个 int32 最大尺寸
- **THEN** 长度依次为 2147483645 和 -1，编码器返回 too_large。

### Requirement: PNG2 — 可重现的单图存储格式

编码器 MUST 由 Wang 使用 binary 和 checksum 实现，按 PNG 签名、IHDR、一个 IDAT、IEND 顺序输出，块 CRC-32 覆盖类型与数据，不含长度。位深 8、颜色类型 6、压缩方法 0、过滤方法 0、无交错；每行以过滤类型 0 开始，保留所有通道字节，包括 alpha 为 0 时的 RGB。不写入源偏移之前、行间填充、时间或其他附属数据。zlib 头为 78 01，按连续过滤数据每 4096 字节划分一个 DEFLATE 存储块，只有最后一块设置 BFINAL，无额外空块。尾部 Adler-32 覆盖过滤数据。MUST 直接在结果缓冲构造，不分配整帧副本或逐行临时缓冲。

#### Scenario: 相同像素来自不同布局

- **WHEN** 对同一图像的紧密缓冲和带填充缓冲分别编码，之后更改源缓冲
- **THEN** 两份输出逐字节相同且不随后续写入变化。

#### Scenario: 存储块切开像素

- **WHEN** 编码宽 1024、高 1 的图像
- **THEN** 过滤后 4097 字节分成 4096 和 1 字节两块，解压后最后一个 alpha 字节及过滤字节都与原约定一致。
