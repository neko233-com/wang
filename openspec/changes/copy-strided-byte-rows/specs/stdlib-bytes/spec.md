## ADDED Requirements

### Requirement: B16-copy-rows — 带步幅的字节行复制

binary MUST 用 Wang 提供 `copy_rows(dst, dst_offset, dst_stride, src, src_offset, src_stride, row_bytes, rows) -> bool`，缓冲为 bytes，其余参数为 int32。第 i 行的起点是本侧 offset 加 i 乘 stride。成功只覆盖每个目标行的前 row_bytes 字节，按调用前的源字节生效，包括同缓冲、不同步幅的重叠区域；不分配临时图像或行副本。此约定不提供并发隔离。

所有数值参数必须非负，两端偏移不得超过各自长度。此后零行或零宽 MUST 直接成功。非空时两侧步幅至少为行宽，最后一行有效数据必须完整落在缓冲中，不要求末行填充。全部检查先于写入，不能依赖溢出后的末地址；非法时 MUST 返回 false 且目标不变。

#### Scenario: 同缓冲向两侧展开

- **WHEN** 对 `abcdefghijklmn` 复制四行、每行两字节，源偏移 3、步幅 2，目标偏移 0、步幅 4
- **THEN** 返回 true，结果为 `decdfgghhikljk`，即使按单一方向复制会破坏未读行。

#### Scenario: 空区域和最后一行

- **WHEN** 零宽、偏移恰为各自缓冲长度，或目标末行短一个字节，或两行之间的步幅为 int32 最大值且越界
- **THEN** 第一种返回 true，后两种返回 false，均不写入；修正目标范围后可以原样重试。
