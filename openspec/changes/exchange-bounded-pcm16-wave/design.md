## Context

遵循 Microsoft 的 [RIFF 容器](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-)和 [WAVEFORMATEX 字段关系](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/ns-mmeapi-waveformatex)。本接口主动收窄为先 fmt 后 data、零填充、一个连续 PCM16 数据块；不声称覆盖所有合法 WAVE。

## Goals / Non-Goals

检查器无需复制数据或读遍样本，成功后给调用者绝对偏移。重新封装时只需一份输出负载。不做设备播放、重采样、混音、格式转换、元数据保留、递归解析、RF64、RIFX、WAVE_FORMAT_EXTENSIBLE 或压缩解码。

## Decisions

- 先核对预算、完整窗口和 RIFF 尺寸。每次消耗一个块预算；先以 int64 比较块大小与剩余字节，然后才能缩窄和推进。比较 FOURCC 使用大端整数对应 ASCII 排列，非标识字段全部小端。块长度即便为零也会前进八个字节。
- 以 int64 计算每秒字节数，拒绝超过四字节的结果。输入声道为 1 或 2，采样率正且字节率合法，意味着采样率适合 int32。只验证结构，不扫描或解码任意元数据内容。
- 导出时先用可用上界除以帧宽检查帧数，源采用减法判断剩余空间，最后检查包含 44 字节头的精确预算。失败仅构造状态及空数据，不申请样本大小的缓冲。成功时复用 binary.copy 完成独立输出。

## Risks / Trade-offs

解析结果是可复用的偏移，不是绑定输入的借用。调用方要保存同一缓冲并排除并发写入。预算控制算法负载和块数，不能保证宿主有足够可用内存。回退时先撤销新消费点，再移除包和登记。
