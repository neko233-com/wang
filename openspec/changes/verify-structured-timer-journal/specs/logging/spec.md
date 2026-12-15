## ADDED Requirements

### Requirement: 固定时钟的房间事件日志

Windows x64 的房间计时器夹具 MUST 以同一已检查入口分别观察源码 VM、隔离的 ABI 2 归档和自链接原生程序。每路在独立空目录写入，分别比对两个输出流和每个日志文件的原始字节；不得用一次运行的输出充当另一路的参考。该夹具不定义两个输出流之间的顺序。

#### Scenario: 分批交付与被过滤事件

- **WHEN** save 和 timeout 同在 5 ms 到期，36 ms 分两次各取一条；其间额外提交一条 DEBUG，阈值为 INFO
- **THEN** 先交付 save（跳过 3 个周期），再交付 timeout；包括 DEBUG 在内的调用参数均按源顺序各求值一次，DEBUG 不得输出或占用轮换计数

#### Scenario: 同时到期与两个轮换边界

- **WHEN** 45 ms 先交付保留原注册次序的 save 再交付 report，46 ms 交付 closed，前两条可见记录用 pattern，后三条用 JSON，每卷两条且保留两卷
- **THEN** 最旧卷含第 1、2 条，次旧卷含第 3、4 条，当前文件只含第 5 条；应用 stdout 依次含第 1、3、5 条，应用 stderr 依次含第 2、4 条，结构化消息保留字面 `{}`，嵌套值保留类型，逐条以 LF 结束
