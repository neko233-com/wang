## ADDED Requirements

### Requirement: R6 — 显式导入的 Wang 语言扩展插件

用户 MUST 能用普通 Wang 包中的 `@extension` 或 `@extension("Alias")` 给已有接收者增加方法。声明必须是有接收者和 Wang 函数体的公开同步非泛型自由函数，最多一个注解，别名是单个合法非关键字标识符。函数上的非法声明报 E_EXTENSION_DECL。方法别名替代该函数的隐式 UFCS 名，原函数仍可限定调用，其他自由函数的 UFCS 保持原规则。仅自身和直接导入该模块的文件可用显式扩展；清单依赖、传递导入和导入别名不扩大可见性。

常规方法优先，本文件扩展优先于导入，同级冲突 MUST 报 E_EXTENSION_AMBIGUOUS 并给出可限定调用的候选。解释器、归档与 Cranelift 对支持类型复用已解析函数键，接收者及实参按顺序各求值一次；原生可达性包含所调用的实现而非整个插件，不依赖热更宿主。

#### Scenario: 用户扩展与别名
- **WHEN** A 直接导入 B，B 导入提供 `@extension("Tag") pub fn label(text: string)` 的 C
- **THEN** B 能调用 `text.Tag()`，A 不能，除非也直接导入 C。以别名直接导入两次仍只有一个候选。

#### Scenario: 冲突与解除冲突
- **WHEN** 两个直接导入的插件给同一类型添加同名方法
- **THEN** 点调用报告歧义，用户可通过模块别名加原函数名直接调用任一实现。

### Requirement: R7 — 扩展插件脚手架

`wang new` 和 `wang init` MUST 提供 `--template extension`，生成可作 path / Git 依赖的 Wang 库及调用示例测试。目标已存在时不得覆盖既有模板文件。旧热更模板保持独立。

#### Scenario: 创建并消费扩展包
- **WHEN** 用户创建模板，另一个项目声明并导入该依赖
- **THEN** 示例方法可按类型检查，显式 native 且关闭热更宿主时仍可调用。
