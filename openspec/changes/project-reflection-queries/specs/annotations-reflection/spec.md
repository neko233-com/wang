## ADDED Requirements

### Requirement: R9-projection — Cranelift 对齐解释器的只读元数据语义

Cranelift MUST 对 Reflect.Kind、Fields、Annotations、Has、Get、FieldType、FieldAnnotations 和 FieldGet 使用与解释器相同的目标顺序、类型/函数/全局前缀、检查器键、字段顺序及注解参数规则。支持混用字符串字面量和动态表达式。每个动态实参从左到右只求值一次，即使命中不可能；每次返回独立数组。未命中分别为空串、空数组、false。重复同名注解的读取只看第一次，枚举仍保留重复和顺序。位置键允许前导零和单个正号；命名 value 优先于首个位置值。 字符串数组直接输出或插值时使用方括号，元素之间用逗号和一个空格分隔。

#### Scenario: 未命中仍有副作用
- **WHEN** 固定为不存在的类型且字段、注解、键由带计数的函数提供
- **THEN** 三个表达式按源码顺序各执行一次，结果为空串。

#### Scenario: 方法、重复注解与数组
- **WHEN** 使用 fn:Class.method 和动态参数键 +001，或改写返回的字段数组再查询
- **THEN** 取第一个匹配注解的第二个位置值，下一次字段数组仍是原来的顺序和内容。
