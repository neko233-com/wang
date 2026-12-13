## ADDED Requirements

### Requirement: R18-script-entry — 独立脚本入口
仅脚本入口 SHALL 可使用顶层语句、import 和普通声明。语句原序进入隐式函数，let/var 为局部。导入模块仍用普通语法；显式 main 使用完整模块规则，不得混入自由语句。入口支持 UTF-8 BOM、首行 #!，错误指向原始行列。

#### Scenario: 脚本语句与退出
- **WHEN** 使用脚本入口且不显式声明 main
- **THEN** args 为字符串数组。脚本语句及 import 可在完整表达式后于换行、右花括号或 EOF 省略分号。同一行多条语句仍须分号隔开。显式 return 传递整数退出码，空返回为 0。没有脚本级 return 时，末尾未写分号的表达式回显一次（void 除外）。

#### Scenario: 正常模块不变
- **WHEN** 相同顶层语句交给 run、check 或作为 import 目标
- **THEN** 仍按普通模块处理，不隐式生成入口。

#### Scenario: 算术结果
- **WHEN** 脚本裸尾表达式或返回 any 的函数计算整数或浮点算式
- **THEN** 保留实际计算类型，不能用 any 作为算术运算类型。
