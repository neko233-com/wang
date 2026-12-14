## Context

现有 Bytes 是定长 Wang 持有缓冲区，已有小端整数读写能无损处理一个 4 字节窗口。数字 cast 不是 bitcast；把存储和数值转换分开才能证明原始位型不变。

## Decisions

Float32Column 持有 readonly rows 与 data。工厂按已有 SoA 容量上界申请一块 `rows*4` 负载。set/get bits 在计算索引前检查行号、shape 和完整 buffer 大小，之后用既有小端 4 字节整数读取/写入。所有 32 位模式都可保留，NaN 不被读取时规范化。运行期拒绝后即使原生测试回调返回，仍用负偏移哨兵阻止任何加载/写入。

## Trade-offs

这是 binary32 编码的定长原始列，不承诺通用数组/Span、对齐本机浮点指针、数值 bitcast 或 SIMD 算术。字节负载大小独立于 bytes 元数据/原生终止哨兵及外部类描述对象，不声称堆总大小或吞吐量。
