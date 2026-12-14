## ADDED Requirements

### Requirement: R9-hosted-handles — Linux 整数所有权
Linux x86_64 native MUST 在整数句柄子集遵循 R8，强引用计数与弱升级按同一临界区串行，帧结束后引用访问必须显式失败。不得因编译器运行在另一系统而改变可表示类型。

#### Scenario: 多线程和帧扩容
- **WHEN** 启动多个持有同一 arc 的任务并在循环中克隆，或保留跨帧扩容的早期引用
- **THEN** 任务中读取稳定，早期引用在结束前有效，失效 weak 升级为 void。
