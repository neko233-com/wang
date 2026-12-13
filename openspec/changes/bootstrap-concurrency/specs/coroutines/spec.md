## ADDED Requirements

### Requirement: R8-try-send — 非阻塞尝试发送
解释器、Cranelift native、wang2cpp 和自举编译器 MUST 在同一互斥区检查容量并在成功时将值准确入队一次。满或已关闭时立即返回 false，不等待消费者，不丢弃队首或写入被拒的值。

#### Scenario: 容量一
- **WHEN** 空通道连续尝试发送 41 和 42，取出后尝试发送 43 再关闭
- **THEN** 前两次依次返回 true、false，取出 41；关闭后仍可取出 43，再尝试发送返回 false。
