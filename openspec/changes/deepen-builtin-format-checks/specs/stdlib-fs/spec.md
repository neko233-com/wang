## ADDED Requirements

### Requirement: R7-path-chunk-parity — 原生路径与读取一致性
原生 Sys.FsNormalize MUST 使用与文件访问相同的沙箱根和路径检查；相对路径的 Sys.FsJoin 必须从沙箱根开始并规范化点段。Sys.FsReadChunk 的 max 参数 MUST 按解释器限制在 1 至 1048576 字节。

#### Scenario: 读零请求与路径组合
- **WHEN** 连接两个相对路径，或传入 0 字节的读取上限
- **THEN** 连接结果为规范化绝对路径，读取上限按 1 字节处理，文件尾仍返回空串。
