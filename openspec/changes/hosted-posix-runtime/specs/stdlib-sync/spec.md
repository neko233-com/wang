## ADDED Requirements

### Requirement: R10-posix — Linux hosted 同步
Linux hosted native MUST 提供由线程安全句柄表管理的同步原语，按现有 100–133 接口返回信封，错误种类的句柄返回 InvalidState。等待超时按单调时钟计算；条件等待在释放锁和登记等待之间不得丢失信号，返回前重新获取锁。

#### Scenario: 超时与重用
- **WHEN** 屏障先有超时参与者，随后完成多轮正常会合，互斥锁持有者再次尝试加锁
- **THEN** 超时不污染后续轮次，非重入获取在期限内返回失败，等待组与条件变量仍可复用。

### Requirement: R11-notify — 条件通知隔离与数值边界
解释器、Windows x64 与 Linux hosted native MUST 只向已登记的等待者分发通知。signal 只唤醒一个，broadcast 唤醒当前全部；不得跨条件变量或保存到未来。AtomicI64 经 JSON 信封返回时 MUST 保留符号与全部 64 位。

#### Scenario: 等待、唤醒与重入
- **WHEN** 两个任务持同一把锁先后进入等待，主线程依次单唤醒、广播并在最后做一次空等待
- **THEN** 两次通知分别放行一人，等待返回时持有原锁；空等待超时。

#### Scenario: 原子量跨符号边界
- **WHEN** 有符号最大值执行 fetch-add(1) 再 fetch-sub(1)
- **THEN** 依次返回最大值和最小值，最终恢复最大值。
