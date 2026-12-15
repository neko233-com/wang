# selfhost 语法子集扩展（Wang-in-Wang）

> **历史研究原型，不是正式工具链。** 本页描述的是可选的 Wang 子集解释器。
> 它和[独立的子集编译器](selfhost-compiler.md)共用 [Wang 解析器](../selfhost/parser.wang)，
> 不代替[正式的 Rust 编译器](implementation-policy.md)，也不要求编译器自举。

输入给该解析器的文本也要把 `if`、`else if`、`while` 的**完整条件**放在圆括号内。
例如将 `if ready() { ... }` 改成 `if (ready()) { ... }`，将 `while (a) && b { ... }`
改成 `while ((a) && b) { ... }`。子集解析器沿用自己的分隔符错误，不输出
[正式解析器](language-reference.md)的 `E_CONDITION_PARENS`。

## 1. 新增语法子集

共享前端还解析 `[T]` 类型和数组字面量（后缀 token 17，aux 为元素数）。嵌套数组的上下文类型检查和按下标写入由[编译器](selfhost-compiler.md)实现，不是本页求值器的功能。

在原有子集（整数 / `let` / `if` / `while` / `fn` / 比较 / 显式路径模块）之上新增：

### 1.1 字符串字面量

- 词法：kind 6。`"..."`，**无转义、无内嵌引号、无换行**（可行子集）。
- 值语义：tagged `Value`（tag 2，`s` 字段）；可赋值、比较、作为函数实参。
- `+`：任一侧为字符串即做字符串拼接，结果为字符串。
- `==` / `!=`：同 tag 且内容相同返回整数 1 / 0；跨 tag 返回 0。
- 关系比较（`<` 等）仍只作用于整数；字符串关系比较不在子集内。
- 真值：空串为假，非空串为真。

### 1.2 `var` 与类型注解

- `var x: int64 = ...;` 解析为与 `let` 相同的节点（kind 1），语义为可变重绑定
  （子集内 `let` 也允许重绑定，二者无差异）。
- 类型注解只为**词法/语法层支持**：`:` + 类型名、`->` + 返回类型名。类型名支持
  可选 `<...>` 泛型参数（如 `Map<string, int64>`），解析器跳过，**不做类型检查**，
  所有值运行时仍统一为 `Value`。
- `fn f(a: int64, s: string) -> int64 { ... }` 可解析；参数名按位置绑定。

### 1.3 `struct` 定义 + 字段访问

- `struct Name { field: Type; ... }` → `Node.kind 7`，字段名存于 `Node.args`。
- 构造：`new Name { field: expr, ... }` → RPN：`字段名标记(kind 8)` + 值表达式
  交替，末尾 `构造标记(kind 9)`。构造时校验类型已定义且字段名属于声明字段。
- 访问：`obj.field` → `字段访问标记(kind 7)`；结构体实例（tag 5）按名取字段。
- 字段可为整数或字符串，也可为 list / map / 结构体引用（值统一为 `Value`）。

### 1.4 `List.New()` / `push` / `get` / `len`

- `List.New()` → tag 3 值，内部 `List<Value>`。
- `xs.push(v)`：追加，返回整数 0（mutator）；`xs.get(i)`：按整数下标取值；
  `xs.len()`：返回整数长度。
- `Map.New()` → tag 4 值，内部 `Map<string, Value>`。
- `m.set(k, v)` / `m.get(k)` / `m.has(k)` / `m.len()`；键只接受整数或字符串，
  内部规范化为 `i:<int>` / `s:<str>` 前缀串，避免整数 1 与字符串 "1" 冲突。
- 方法调用 RPN：对象值 + 实参（源序）+ `方法标记(kind 11, aux=参数数)`。
  容器为引用语义：`let`/`var` 绑定的值被 `push`/`set` 就地修改。
- 额外内置：`len`（list/map/string）、`has`（map）。

### 1.5 求值器形态

- `Value` 为单一 tagged 类，递归持有 `List<Value>` / `Map<string, Value>`，
  不使用 `any` 与 `as` 转换；构造器 `blank/new_int/new_str/new_list/new_map/new_struct/new_fname`。
- `Flow` 保留原公开字段 `returned/value/steps/overflow`（`value` 为整数投影），
  新增 `val: Value` 供函数返回与表达式传播使用；`eval_program` 返回 `int64`。
- 步数预算（默认 100000）、调用深度上限 8、纯 `(program, env)` 求值均保持不变。

## 2. Golden 语料

新增 6 个 case，三方（`input.wang` 子集输出 / `host.wang` 真 Wang 输出 /
`expected.txt`）逐字节一致：

| Case | 特性 | 结果 |
|---|---|---|
| case11_string | 字符串赋值、拼接、比较、函数实参 | 2 |
| case12_var_typed | `var` + 参数/返回/绑定类型注解 | 12 |
| case13_struct | `struct` 定义、字面量、int/string 字段访问 | 7 |
| case14_list | `List.New/push/get/len` | 12 |
| case15_map | `Map.New/set/get/has`（string 与 int 键） | 16 |
| case16_combined | struct 含 list/map + 类型化函数参数 | 12 |

新增 case17_loop_control：累加 1、3、5，验证复合赋值、取余、跳过和提前退出。`runner.ps1`：17 passed, 0 failed, 17 total。

## 3. 边界（明确未实现）

- **无真 `import`**：模块仍是显式路径列表 + `use "...";` 文本包含（深度上限 8），
  没有命名空间、依赖图、符号解析。
- **无闭包、无递归**：函数只看到自己的参数；顶层 `fn`/`struct` 提升；调用深度 8。
- **无泛型**：`<...>` 只被词法跳过，不实例化、不检查。
- **仅简单变量可赋值**：`var` 支持 `= += -= *= /= %=`，不支持字段赋值。`let` 和函数参数不可写。分支透传 `break`/`continue`，由最近一层循环消费，不能跨函数。
- **无字符串关系比较、无数组索引语法 `xs[i]`**：用 `xs.get(i)`。
- **无 AOT 自举**：`build-bin selfhost/main.wang` 只是把解释器编译成 exe，
  不是把编译器自身编译成 exe。独立编译器的三代重建和由第三代构建本解释器的证据见 [编译器门禁](selfhost-compiler.md)。
- **无类型检查、无 span 诊断、无 `.wanglib` / Wasm / 热重载**。

## 4. 离真 Wang 还差什么

1. 真类型系统：`int64/int32/string/bool/List<T>/Map<K,V>/any` 的静态检查与
   转换，子集把一切当 `Value`。
2. 控制流：共享解析器可识别 `for i in 0..n`，但本页的历史求值器不执行这种区间循环。
3. 表达式：链式比较、`&&`/`||`、索引 `xs[i]`、方法链、插值串、
   转义串、raw string。
4. 声明面：`pub`、`class` 方法、`self`、trait/impl、`extern`、`async`/`await`。
5. 模块与包：`import` 语义、`wang.toml`、依赖 `git + tag`、可见性。
6. 编译器自身：`check`/`test` 诊断、AST/字节码/codegen、AOT、固定点自举证据。

## 5. 验证（实机命令与数字）

在 `C:\Users\14170\Desktop\Code\neko233-Projects\wang` 执行，编译器
`target\debug\wang.exe`（2026-12-11）：

```powershell
$w = ".\target\debug\wang.exe"
& $w check selfhost\main.wang
# ok: 7 module(s), 121 function(s), 8 struct(s)

& $w test tests\selfhost_gate.test.wang -j 1
& $w test tests\selfhost_gate.test.wang -j 1 --native
# 4 passed / native: 4 passed

& $w test tests\selfhost_extended.test.wang -j 1
& $w test tests\selfhost_extended.test.wang -j 1 --native
# 10 passed / native: 10 passed

& $w test tests\selfhost_grammar.test.wang -j 1
& $w test tests\selfhost_grammar.test.wang -j 1 --native
# 8 passed / native: 8 passed

pwsh -NoProfile -File .\selfhost\runner.ps1
# result: 17 passed, 0 failed, 17 total

& $w build-bin selfhost\main.wang --backend native --no-plugins -o <temp>
# wrote <temp>\main.exe (7 module(s), plugins off)
```

native exe 对全部 16 个 case 的输出与解释器逐字节一致：`native-parity: 16 passed`。

## 6. 语法踩坑（本仓库实测）

- Wang 源文件中字符串内的 `{` / `}` 需写 `\{` / `\}`，`"` 需写 `\"`。
- `val` 是 Wang 保留字（等同 `let`），不可作字段/参数名。
- 相对导入按当前文件目录解析；`(expr) as T` 不支持，先绑局部变量再 `as`。
- 顶层 `var` 全局在 native AOT 下不持久；状态一律用局部 `let` + 参数显式传递。
