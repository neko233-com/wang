## ADDED Requirements

### Requirement: R12-pe-unwind — 运行时可达性与异常表
Windows 自链 MUST 识别 COFF 关联 COMDAT，保留存活代码所属的 .pdata 与所引用的 .xdata。不得将未使用函数的展开记录作为独立的代码根。保留记录按 BeginAddress 排序并由 PE 异常目录指向有效字节，不含对齐填充。关联节索引越界或有效重定位引用无效节时拒绝链接。

#### Scenario: 死代码在存活代码之前
- **WHEN** 两个分节函数各有展开记录，但前一个不可达
- **THEN** 后一个的展开信息仍指向布局后的正确代码与数据，表中无前一个函数记录。
