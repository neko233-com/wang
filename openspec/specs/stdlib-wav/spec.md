# stdlib-wav — 受限 RIFF PCM16 WAVE

## Purpose

定义工具链对单个 WAVE 窗口的 PCM16 结构检查和可重试导出，不提供音频设备或压缩格式支持。

## Requirements

### Requirement: W1-inspect — 受限的单段 PCM16 WAVE 窗口

内置 wav MUST 用 Wang 提供 `inspect_pcm16(data, offset, length, max_frames, max_chunks)`。输入为 bytes 和四个 int32。窗口必须恰好是一份 RIFF/WAVE；所有字段使用小端，块长度不含自身头及填充。只接受唯一的 fmt 空格块和唯一的 data，fmt 必须在前，长度为 16 或带零 cbSize 的 18。格式为标签 1、16 位、单或双声道，正采样率，块对齐为声道数乘二，字节率等于采样率乘块对齐且适合无符号四字节。data 长度必须为整帧，允许零帧。其他顶层块按长度跳过，奇数长度后必须有一个零填充字节；不得在 data 后提前结束检查。

#### Scenario: 交错帧的长度
- **WHEN** 立体声 data 块内容为两字节，或单声道 data 块内容为两字节
- **THEN** 前者不足一帧，后者为一帧，只有后者通过长度检查

### Requirement: W1-limits — 输入检查和原始偏移

负预算、非法窗口、容器错误、块错误、格式不支持或不一致、重复、顺序错误、缺块、残帧及超限 MUST 显式拒绝，不返回部分元数据。检查每个子块前核对块数预算（包括未知块），读到 data 时核对帧预算。成功后返回绝对 pcm_offset、pcm_bytes、frames、channels、sample_rate，不复制、持有或修改输入。不得将未检查的无符号长度先截断到 int32 再计算末地址。

#### Scenario: 包内偏移、附加块与限额
- **WHEN** 非零偏移的合法立体声窗口在 fmt 前有奇长补零块、data 后也有额外块，块数或帧数不足后再给足
- **THEN** 分别报告 chunk_limit、frame_limit，成功后可按返回的绝对位置读取原始交错样本，输入不变

#### Scenario: 后缀拒绝和空轨
- **WHEN** data 后有重复块或不完整头，或合法 fmt 后是空 data
- **THEN** 前者均失败且不泄漏已解析结果；后者成功，返回零帧

### Requirement: W2-export — 确定性 PCM16 封装

`encoded_len_pcm16(frames, channels)` MUST 返回 44 + 2×frames×channels，负帧数、非法声道数或超过 int32 时返回 −1。`encode_pcm16(pcm, offset, frames, channels, sample_rate, max_bytes)` MUST 在分配结果负载前校验参数、完整输入窗口和包含头部的输出限额；超限失败返回空结果，可以原样重试。成功时输出独立 bytes，仅包含标准 RIFF/WAVE、16 字节 fmt 和全部指定帧，原始小端交错样本字节保持不变。

#### Scenario: 立体声提取单声道
- **WHEN** 从音频片段取两个单声道样本，预算先为 47 再为 48 字节
- **THEN** 第一次返回 byte_limit 且没有部分结果，第二次返回恰好 48 字节的有效文件，之后修改原输入不改变输出
