## ADDED Requirements

### Requirement: F1 数值失败边
整数除余与浮点比较 MUST 执行同一个已检查的数值规则。整数零除数在运行期失败；有符号最小值除 -1 回绕，余数为零。浮点 `< <= > >=` 遇任一 NaN 必须诊断 `cannot compare NaN`。浮点 `== !=` 保持 IEEE 结果，不触发该诊断。

#### Scenario: 运行期 NaN
- **WHEN** 已检查的有序关系两侧实参各有副作用，其中一侧在运行期生成 NaN
- **THEN** VM 与独立 Cranelift 程序按左到右各求值一次，报告诊断，并停止执行后续语句。

#### Scenario: IEEE 非错误边界
- **WHEN** 对 NaN 做相等与不等比较，比较正负零，或对无穷大与有限数排序
- **THEN** VM 与 Cranelift 都按 IEEE 定义给出结果。
