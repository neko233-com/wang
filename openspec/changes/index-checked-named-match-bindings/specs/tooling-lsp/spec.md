## MODIFIED Requirements

### Requirement: R7-editor-symbols — 单文档符号服务 [partial]

Wang MUST 通过共享 AST 分析为 Rider / IDEA、VS Code、OpenIDEA 与 TypeScript 提供单文档符号查询。位置为零基 UTF-16 偏移。重命名仅允许局部、参数、循环变量，必须解析插值并保护作用域、同名遮蔽和冲突。无效输入或未知接收者不得猜测跳转。跨模块索引、完整 LSP 和项目级重构为 [planned]。

#### Scenario: 编辑器符号协议
- **Given** 以 stdin 传入合法源码，**When** 运行 `wang editor --offset N`，**Then** 输出由制表符分隔的种类、名称、声明与引用 UTF-16 起点，找不到则报错。不执行源码，不装载依赖。

#### Scenario: 重命名
- **Given** 存在两个同名局部变量的不同作用域，**When** 使用 `--rename NAME` 检查候选名，**Then** 成功只返回当前符号位置，保留其他作用域、注释和普通字符串，非法或已占用名称返回非零。

#### Scenario: Checked named enum payload in a single buffer
- **WHEN** a self-contained module checks and a named enum case binds a payload in a match arm
- **THEN** the editor MUST expose a local declaration and its guard and result uses at their zero-based UTF-16 starts, independent of same-spelling bindings in other arms
- **AND** case names and ordinary constructor arguments MUST NOT become local declarations at the pattern site

#### Scenario: Unproven bindings and discards
- **WHEN** a named case uses a discard or the checker cannot prove the binding in the current buffer
- **THEN** no editable binding may be inferred from the argument spelling or from an unrelated outer declaration
- **AND** renaming a checked named payload binding to `_` MUST be rejected
