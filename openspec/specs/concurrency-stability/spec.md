# concurrency-stability

## Purpose

定义同一进程反复执行的 Wang VM 并发与隔离回归，覆盖多实例、通道背压和关闭、协作取消及沙箱授权。此专项不替代原生程序、长时间运行或操作系统句柄计数。

## Requirements

### Requirement: Per-VM dispatch isolation

在支持线程的宿主上，专项 MUST 复用同一个已检查程序和两个独立的 VM，各执行 100 轮。每轮在两实例中交换互斥的文件授权，在派发前同步。根 VM 全局变量、标准输出和授权 MUST 不串到另一实例，工作任务必须继承所属 VM 授权。

#### Scenario: Opposite grants and blocked reads
- **WHEN** 一个实例只有读取权、另一个无权限，两者轮流改变授权后同时派发任务
- **THEN** 子任务和所属根 VM 看到相同的授权；无权一方的实际读取请求返回 PermissionDenied，不依赖被读取文件是否存在。

### Requirement: Bounded communication and cooperative cancellation

单生产者与多生产者发送 MUST 无丢失或重复，每个生产者的消息次序不变。通道填满、关闭和协作取消 MUST 可观察。测试驱动程序必须有进度截止，超时或任一失败直接判失败，不得重试。

#### Scenario: Capacity, close and cancellation
- **WHEN** 容量已满时尝试发送、关闭后排空队列，或在工作任务已发就绪信号后取消
- **THEN** 满队列拒绝非阻塞发送，已排队消息仍可读，关闭后再阻塞收发返回对应诊断；取消的任务 Join 失败并报告已取消，后续正常派发不受影响。
