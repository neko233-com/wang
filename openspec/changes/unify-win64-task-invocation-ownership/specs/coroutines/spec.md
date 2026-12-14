## ADDED Requirements

### Requirement: Win64 ordinary invocation plan migration [planned]

Win64 MSVC 普通启动的受检计划 MUST 由真实目标和逐项同型的有序参数构造，由现有发射器直接消费。归属不明的参数 MUST NOT 仅凭槽位表示获得释放权限。

#### Scenario: 正常计划不改变既有表达式顺序

- **GIVEN** 同步普通 FnRef 和至多四个现有同型实参，包括局部 Arc 和直接构造的 Arc
- **WHEN** 首批计划替换现有分类器
- **THEN** 每项按原顺序只求值一次，借入与移动有别，既有调用符号、引用次数和默认结果不变

#### Scenario: 证明不足与内部矛盾不能混用

- **WHEN** 一个现有合法调用的变体或数值宽度未覆盖，或已选 FnRef 的受检签名与其目标定义矛盾
- **THEN** 前者不进入新协议且首批保持原有行为，后者明确拒绝，不能改作无析构标量

### Requirement: Win64 invocation and domain retirement gate [planned]

同一正式实现 MUST 分开证明交接前回滚、交接后唯一清理及失败域静止。清理与通知完成之前 MUST NOT 归还最后一张域票或复用用例状态。

#### Scenario: 无回执与真实失败回执

- **WHEN** 后续实参退出、上下文分配失败、消费后无法分配回执，或已有回执时服务拒绝或 TLS 初始化失败
- **THEN** 交接前只由调用者逆序回滚已初始化项，交接后只由消费方清理，均不执行用户本体
- **AND** 无回执不暴露占位 Task；有回执则仅在释放之后发布 Failed，Join、IsCancelled 与迟到 Cancel 均为 false，IsFailed 为 true

#### Scenario: 关闭后只有本域影响失败收尾

- **GIVEN** 可恢复根错、已返回本体但仍有后代的任务，以及共用 token 且与用例状态隔离的外来工作
- **WHEN** 同一截止时间内本域完成清理与终态通知，或本域仍有未归还的票
- **THEN** 保留首因，仅前者可开启下一例；后者追加未静止原因并停止，外来工作不受撤销也不延长预算

#### Scenario: 续体重挂与内部计时器

- **GIVEN** 一个已重挂的逻辑帧、其真实内部计时任务，以及共享服务上更早到期的外来计时器
- **WHEN** 关闭与就绪竞争，另有一次迟到投递
- **THEN** 帧与内部计时任务各认领并归还一张票，已初始化捕获与 spill 只释放一次，迟到投递无效；本域不等待或缩短外来计时器
