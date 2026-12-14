## ADDED Requirements

### Requirement: 集合谓词跨调用边界
Cranelift native MUST 将集合谓词结果转换为调用目标签名要求的布尔表示，不允许因运行时槽为 i64、布尔形参为 i8 而触发验证器错误。

#### Scenario: 直接传递 Has
- **WHEN** 将 Map.Has 或 Set.Has 结果不经中间局部变量直接传给接收 bool 的函数
- **THEN** 命中和未命中的结果都与 VM 一致，且能用 native 编译自举编译器。
