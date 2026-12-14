## MODIFIED Requirements

### Requirement: R4 语句控制流
检查成功的函数体 MUST 降为 VM 与 Cranelift 共同消费的结构化语句 IR。IR 保留词法作用域、条件分支、循环回边及其显式目标、循环退出和返回。区间边界 MUST 由左至右各求值一次，采用检查后的整数符号比较，计数变量不得泄漏出循环。查询 MUST 从同一个语句模型投影；查询序列化不是可执行字节码，内部编号不承诺跨版本稳定。

#### Scenario: continue 与 break
- **WHEN** 运行或查询含 continue 和 break 的 while 或半开区间循环
- **THEN** while 的 continue 指向条件，区间的 continue 指向步进，break 指向其所属循环之外的后继，return 不产生后继。内层循环的跳转不退出外层。

#### Scenario: 带副作用与高位的边界
- **WHEN** 区间起止表达式依赖可观察状态，且类型为 uint64、边界跨符号位
- **THEN** 两端按源码顺序各求值一次，以无符号比较排除右端点；结束后外部同名绑定不变。

#### Scenario: 检查拒绝控制流
- **WHEN** 在循环外使用 break 或 continue，或者传入非布尔条件、非整数区间
- **THEN** 在检查期拒绝，不生成可执行语句 IR，不运行用户代码。