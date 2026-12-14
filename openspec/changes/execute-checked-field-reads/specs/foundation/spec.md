## ADDED Requirements

### Requirement: F1 Checked field reads

VM 与 Cranelift MUST 从当前已检查项目共享类字段、值字段、限定全局和枚举常量的读取计划。实例接收者只求值一次；静态限定符不求值。值字段继续按已验证布局读取；类仍保持引用语义，原生仍拒绝引用已裁切模块。读取计划不增加可写权限，不跨热加载保存模块编号或字段槽位。

#### Scenario: Same short name with distinct declarations
- **WHEN** two modules expose a same-named class/enum with different field positions or values
- **THEN** both backends use the checked owner and preserve receiver effects and reference aliasing.

#### Scenario: New checked project renumbers modules or fields
- **WHEN** VM reload changes import or class declaration order
- **THEN** reads use the new checked identity and the existing valid migrated state.

#### Scenario: Pruned static owner
- **WHEN** a reachable qualified global or enum constant belongs to an excluded module
- **THEN** Cranelift refuses the reference instead of silently including or inlining it.
