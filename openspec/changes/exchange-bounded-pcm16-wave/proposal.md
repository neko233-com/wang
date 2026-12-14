## Why

已有 binary 可以处理定宽字段和交错声道，但每个素材工具仍要重复验证 RIFF 尺寸、帧边界和预算。需要在同一包缓冲区定位 PCM16，并能重封装裁剪出的片段。

## What Changes

- 纯 Wang 检查单段单/双声道 PCM16 LE WAVE 窗口并导出标准最小头。
- 提供从包内合成立体声样本提取右声道子片段的实际用例，不接触声卡或外部文件。
- **BREAKING**：新增内置导入名 wav。已有同名外部依赖需改键并更新导入和限定名。

## Capabilities

### New Capabilities

- `stdlib-wav`：限额检查、定位及显式预算下的 PCM16 WAVE 交换。

### Modified Capabilities

无。

## Impact

仅新增包、示例、测试、登记、索引及文档，不改宿主、媒体库、语言 ABI 或旧接口。
