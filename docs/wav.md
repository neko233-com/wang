# wav：定位和导出 PCM16 WAVE 片段

`import wav;`。针对游戏资源包的**单段、小端、16 位有符号整数 PCM**。支持单声道和按左、右顺序交错的立体声；每帧包含每个声道的一个样本。仅检查和封装内存数据，不涉及播放器、声卡、压缩解码、重采样或混音。

```wang
import wav;
import binary;

fn main() {
    let pcm = Crypto.HexDecodeBytes("0080ff7f0100ffff");
    let result = wav.encode_pcm16(pcm, 0, 2, 2, 48000, 52);
    if (!result.ok) { Panic(result.code); }
    let info = wav.inspect_pcm16(result.data, 0, result.data.Len(), 2, 2);
    if (!info.ok) { Panic(info.code); }
    AssertEq(info.frames, 2);
    AssertEq(binary.read_signed_le(result.data, info.pcm_offset + 6, 2), -1);
}
```

[完整示例](../examples/clip_channel.wang)从已有资源窗口定位四帧立体声，使用 `binary.copy_rows` 取出第 2、3 帧的右声道，再导出单声道片段。

## 检查一个窗口

`inspect_pcm16(data: bytes, offset: int32, length: int32, max_frames: int32, max_chunks: int32) -> Info`。offset 和 length 以字节计；指定的窗口必须恰好是一个 RIFF/WAVE。窗口之外可以有其他资源。

- 成功时 `ok=true`、`code=""`。channels、sample_rate、frames 分别为声道数、每秒帧数（Hz）、帧数。pcm_offset 是**相对整个 data 的零基字节偏移**，不再加 offset；pcm_bytes 是样本区字节数。第 i 帧的第 c 个声道在 `pcm_offset + 2 * (i * channels + c)`；须先检查 0 ≤ i < frames、0 ≤ c < channels。空轨允许零帧，不能读取样本。
- 不复制、不持有输入；位置只对原始数据有效。检查和使用期间由调用方保证内容不变。检查时间随读取的顶层块数增长，不扫描 PCM 或未知块负载，使用常数额外工作空间。
- 失败时 `ok=false`、pcm_offset 为 −1，其余数值字段为 0，不返回部分结果。先检查非负预算、窗口和 RIFF 头；再按顺序扫描，每个顶层子块（含 fmt、data、未知块）读取前扣一次块预算。读到 data 立即检查帧预算；仍要验完其后所有块才会成功。限额不足可以放宽后重试，并不表示剩余数据已验证。

| 错误 | 条件 |
|---|---|
| `invalid_limit`、`invalid_window` | 预算为负，或字节窗口越界 |
| `invalid_riff` | 少于 12 字节、RIFF/WAVE 标识不符或声明尺寸不等于 length−8 |
| `chunk_limit`、`frame_limit` | 子块数或帧数超限 |
| `truncated_chunk`、`invalid_padding` | 块头或内容不完整，或奇数长度后缺一个零填充字节 |
| `missing_fmt`、`missing_data`、`data_before_fmt` | 缺少必需块，或 data 出现在 fmt 前 |
| `duplicate_fmt`、`duplicate_data` | 重复必需块，即使首个 data 为空也拒绝 |
| `unsupported_format` | 不是下述格式子集 |
| `invalid_rate`、`invalid_alignment`、`partial_frame` | 采样率无效、帧宽或字节率不符、样本区有不足一帧的尾部 |

只接受标签 1、声道数 1 或 2、位宽 16，`fmt `（第四个字符为空格）长度为 16，或长度为 18 且 cbSize 为零。采样率必须为正，帧宽为声道数 × 2，字节率必须等于采样率 × 帧宽且不超过 4294967295。其他顶层块只按长度跳过，不校验内部标签或嵌套内容。块内容长度不含头与填充；奇长块只接受补一个零字节。此范围比通用 [RIFF](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-) 更窄，拒绝浮点、扩展格式、压缩音频、RF64、RIFX 等。字段关系参照 [WAVEFORMATEX](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/ns-mmeapi-waveformatex)。

## 从原始 PCM 导出

- `encoded_len_pcm16(frames, channels) -> int32`：准确长度 44 + 帧数 × 声道数 × 2。负帧数、声道非法或长度超过 int32 返回 −1。不考虑采样率、缓冲或机器剩余内存。
- `encode_pcm16(pcm, offset, frames, channels, sample_rate, max_bytes) -> Encoded`：pcm 为 bytes，其余参数均为 int32。offset 指向第一帧的起始字节，不要求宿主地址对齐。帧数为零时允许指向缓冲末尾。只取指定数量的完整帧；原始 PCM 不含格式信息，调用者负责传入一致参数。
- 依次检查 `invalid_limit`、`unsupported_format`（声道数）、`invalid_rate`、`invalid_frames`（负值）、`too_large`（超过 int32）、`invalid_window`、`byte_limit`。失败时 `ok=false`，code 指明原因，data 为空，不分配整段输出。max_bytes 包括 44 字节头。
- 成功时 `ok=true`、`code=""`，独立 data 只包含 RIFF/WAVE、16 字节 fmt 和 data。原样复制指定的 PCM 字节，不保留附加元数据。输出大小受调用者预算和宿主可用内存约束，预算并不是进程峰值上限。

## 从资源窗口直接提取一个声道

`extract_channel_pcm16(data, offset, length, first_frame, frames, channel, max_frames, max_chunks, max_bytes) -> Encoded`。输入是与 `inspect_pcm16` 相同的完整 WAVE 窗口，不接收已经取出的 `Info` 或裸 PCM。`first_frame`、`channel` 都从零开始；`frames` 是要提取的数量。单声道只能取 0，双声道按 0 左、1 右。零帧可以从原轨末尾提取，仍要求合法声道。

先拒负的输出限额，再完整检查原始 WAVE，直到最后一个块。`max_frames` 限制整个输入轨道，不是所选片段；`max_chunks` 也包括输出所不需要的块。原格式错误保持原 code；非法声道返回 `invalid_channel`，非法子范围返回 `invalid_frames`。`max_bytes` 包括 44 字节头；失败 `ok=false` 且不返回部分负载，限额不足可原样重试。

成功复制各帧的选定样本到同一份最终输出缓冲，不分配片段大小的临时 PCM。样本的两个原字节和采样率不变，输出是独立的标准 PCM16 单声道 WAVE，不保留输入的附加块。不修改或长期持有输入；调用期间不得从其他任务修改它。空片段只写头，不读取样本。此接口不做混音、转换或播放。

新增内置导入名 `wav`。如已有同名外部依赖，修改 `wang.toml` 的依赖键并同步更新导入和限定名。[Windows x64 局部证据](../openspec/changes/exchange-bounded-pcm16-wave/verification.md)，未验其他平台或 Wasm。
