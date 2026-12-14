## MODIFIED Requirements

### Requirement: R1-lock — 互斥锁 / 读写锁 [implemented]

- `Mutex.lock(timeout_ms)` MUST 返回 `bool`：拿到为 `true`，超时为 `false`；
  `unlock()` MUST 释放。`Mutex` 不可重入：同线程重入 MUST 超时返回 `false`，不得挂死。
- `RwLock.read_lock/write_lock(timeout_ms)` 与 `read_unlock/write_unlock` MUST 提供
  读者并发、写者独占。已登记等待的写者 MUST 阻止新读者进入；超时 MUST 撤销登记。不承诺写者之间严格按先后排队。
- `timeout_ms <= 0` 为非阻塞尝试一次。

#### Scenario: R1-lock 场景

- **Given** 一把 `Mutex`，**When** 同线程再次 `lock(200)`，**Then** 返回 `false` 且在
  上界内返回，进程不挂死；随后 `unlock()` 释放。
- **Given** 8 个读者循环读、1 个写者申请写锁，**When** 压测，**Then** 写者在预算内
  拿到锁；报告写者最长等待毫秒数。
