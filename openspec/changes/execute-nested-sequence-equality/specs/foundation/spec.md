## MODIFIED Requirements

### Requirement: F1 Checked scalar sequence equality

VM 与 Cranelift MUST 对完全相同的具体 Array/List 形状使用同一等值计划，包括由两者嵌套且以布尔、整数、名义枚举、浮点或字符串为叶的类型。两侧从左到右各求值一次；每层先检查同一存储，再比较长度和对应元素。不等值只对最终相等结果取反。比较深度从外层的 0 开始，超过 32 的节点视为不等，且不读取该节点。在原生端，完全相同的具体序列形状若有不支持的叶类型，MUST 显式拒绝，不得回退到比较地址。

#### Scenario: Independent allocation and mutation

- **WHEN** 分开分配的同类型数组或列表有相同长度和元素
- **THEN** 两端都判断相等；改变任一元素、次序或长度会改变结果。

#### Scenario: Floating signed zero and NaN

- **WHEN** 不同内层存储的对应元素是正零和负零，或任一为 NaN
- **THEN** 零按 IEEE 等值，NaN 不相等；同一内层存储仍通过别名检查。

#### Scenario: Checked structural depth

- **WHEN** 具体序列在深度 32 以内持有同一存储或相同的空序列，或需要继续比较更深的节点
- **THEN** 两端同样应用别名和空序列规则，同样在深度 32 之后停止；原生生成的代码深度有界。

#### Scenario: Unsupported native leaf

- **WHEN** 默认原生构建遇到完全相同的具体序列类型，但比较所需的叶类型未受支持
- **THEN** 构建报告显式不支持，而不是输出以指针比较冒充等值的程序。
