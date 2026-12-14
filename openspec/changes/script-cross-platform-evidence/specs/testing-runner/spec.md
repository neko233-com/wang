## ADDED Requirements

### Requirement: R9-cross-evidence — 跨平台回归与脚本基准
测试门禁 MUST 核对超过 50,000 条具名确定性向量的分组、唯一性和执行结果。基准 SHALL 对比相同任务的实际输出，报告样本、平台和耗时；未测内存不得记成零。macOS 原生和 Linux 容器结果必须独立记录。

#### Scenario: 不重复计数
- **WHEN** 同一语料执行串行和并行测试
- **THEN** 按文件和函数逐条核实，两个后端及重复执行不累计用例数。
