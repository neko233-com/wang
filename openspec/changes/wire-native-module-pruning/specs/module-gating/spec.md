## ADDED Requirements

### Requirement: M9-explicit-prune — 显式裁剪不能降级
`build-bin --prune` MUST 接受逗号分隔的非空名称，按 ASCII 大小写无关方式匹配模块文件名（不带扩展名）或内置命名空间。与清单禁止集合取并集；显式请求与 VM 模式互斥，auto 不得退回 VM。

#### Scenario: 不执行被裁模块的初始化器
- **WHEN** 导入一个只含未引用全局量的模块并显式裁剪
- **THEN** 原生文件不含该全局量的唯一字符串，保留其余模块的输出。

#### Scenario: 拒绝伪裁剪
- **WHEN** 要求 VM 打包并指定裁剪列表
- **THEN** 退出非零，说明裁剪需要 native。
