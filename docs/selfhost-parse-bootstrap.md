# selfhost parse-only bootstrap（解析层自举固定点）

状态：**parse-only fixed point（部分后端可用），不是编译器自举。**

本文件定义并实测一个可验证的“解析层自举固定点”：纯 Wang 写的
`selfhost/lexer.wang` + `selfhost/parser.wang` 能对 `selfhost/*.wang`
源文件做 tokenize + parse，并由 `selfhost/parse_only.wang` 输出确定性
AST 摘要。**它不 eval，不产出可执行文件，不产生 bit-identical 的编译器
重建。真编译自举仍 `[blocked]`。**

Owner lane：`selfhost/**`、`tests/selfhost_selfparse.test.wang`、
`docs/selfhost-parse-bootstrap.md`。未改 `crates/`，未改 `main.rs`。

## 1. “解析固定点”的准确定义

设 `L` = `lexer.tokenize`，`P` = `parser.parse_program`，`S` = 本文定义的
摘要函数。对源文件 `f`：

```
S(f) = (token_count, stmt_count, func_count, struct_count, string_count, strhash)
```

- `token_count`：`L(f)` 的 token 数，**含末尾 EOF token**。
- `stmt_count`：`P(f)` 的 AST 节点总数，**递归计入 body / alt / class 方法**。
- `func_count`：递归统计 `Node.kind == 6`（含 class 方法）。
- `struct_count`：递归统计 `Node.kind == 7`（`struct` / `class`）。
- `string_count`：`L(f)` 中 kind 6（字符串字面量）token 数。
- `strhash`：按源码顺序遍历字符串字面量，对其**解码后的文本**逐字符做
  32 位 FNV-1a 风格运算（`h = (h + code) * 16777619`，字符 code 为固定
  ASCII 表中的下标，表外用 255；末尾 `% 2^32`）。整条流水线无 `byte[]`，
  解释器与 native AOT 数值一致。

“固定点”指：`selfhost` 的 Wang 解析代码能读回 `selfhost` 的 Wang 源码，
且在两个后端上得到**同一份字节输出**。它不是“编译器编译自身”：没有
codegen、没有链接、没有 AOT、没有类型检查，`S` 只是 AST 的形状摘要。

`wang run selfhost/main.wang -- ...`（求值路径）行为不变：16 个 golden 与
三套原测试双端全绿。解析层新增的 token（kind 12 索引、`import`/
`class`/赋值/`&&`/`||`/转义/`as`/`continue`/`break`/属性节点）在 eval
中遇到会显式报错，**没有假装支持**。

## 2. 实测摘要（2026-12-11，`target/debug/wang.exe`）

native AOT（`wang build-bin selfhost/parse_only.wang --backend native
--no-plugins -o <temp>`）对四个核心源文件：

| 文件 | tokens | stmts | funcs | structs | strings | strhash |
|---|---:|---:|---:|---:|---:|---:|
| `selfhost/lexer.wang` | 1380 | 137 | 21 | 1 | 74 | 349485523 |
| `selfhost/parser.wang` | 4877 | 479 | 16 | 2 | 161 | 2190112567 |
| `selfhost/eval.wang` | 3982 | 370 | 21 | 3 | 70 | 612291669 |
| `selfhost/main.wang` | 179 | 22 | 1 | 0 | 5 | 3564233385 |

输出行样例：

```
parse_only selfhost/lexer.wang tokens=1380 stmts=137 funcs=21 structs=1 strings=74 strhash=349485523
```

解释器后端：

- `selfhost/lexer.wang`、`selfhost/main.wang`：`wang run` 成功，摘要与
  native **逐字节一致**（双跑亦逐字节一致）。
- `selfhost/parser.wang`、`selfhost/eval.wang`：解释器报
  `thread 'main' ... has overflowed its stack` → **[blocked]**。原因不是
  语法不支持，而是宿主解释器的 Wang 调用栈很浅（实测 `fn rec(n)` 递归在
  n≈16–20 即溢出；本解析器为压低帧数已把表达式改成迭代 shunting-yard、
  块循环与尾参内联，但这两个文件自身的嵌套深度仍超预算）。native AOT
  栈更大，四个文件全部成功。

结论：native 后端达成四文件解析固定点；解释器后端仅对 `lexer.wang` /
`main.wang` 达成固定点。跨后端“四文件摘要一致”在解释器侧 **未验证 /
[blocked]**，不宣称全绿。

## 3. 命令与输出

```powershell
$w = ".\target\debug\wang.exe"

& $w check selfhost\parse_only.wang
# ok: 5 module(s), 111 function(s), 5 struct(s)

& $w run selfhost\parse_only.wang -- selfhost\lexer.wang
& $w run selfhost\parse_only.wang -- selfhost\main.wang
# 摘要见上表；双跑字节一致

& $w run selfhost\parse_only.wang -- selfhost\parser.wang   # 解释器: stack overflow [blocked]
& $w run selfhost\parse_only.wang -- selfhost\eval.wang     # 解释器: stack overflow [blocked]

& $w build-bin selfhost\parse_only.wang --backend native --no-plugins -o "$env:TEMP\be-parse-only"
& "$env:TEMP\be-parse-only\parse_only.exe" selfhost/lexer.wang
& "$env:TEMP\be-parse-only\parse_only.exe" selfhost/parser.wang
& "$env:TEMP\be-parse-only\parse_only.exe" selfhost/eval.wang
& "$env:TEMP\be-parse-only\parse_only.exe" selfhost/main.wang
# 四个文件全部成功，摘要见上表
```

回归（全部 PASS）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\selfhost\runner.ps1
# result: 16 passed, 0 failed, 16 total

& $w test tests\selfhost_gate.test.wang -j 1             # 4 passed
& $w test tests\selfhost_gate.test.wang -j 1 --native    # native: 4 passed
& $w test tests\selfhost_extended.test.wang -j 1         # 8 passed
& $w test tests\selfhost_extended.test.wang -j 1 --native# native: 8 passed
& $w test tests\selfhost_grammar.test.wang -j 1          # 8 passed
& $w test tests\selfhost_grammar.test.wang -j 1 --native # native: 8 passed

& $w test tests\selfhost_selfparse.test.wang -j 1        # 3 passed
& $w test tests\selfhost_selfparse.test.wang -j 1 --native # native: 3 passed
```

## 4. 新增测试为何不用 golden case17

`selfhost/cases/<case>/` 的 golden runner 会**求值** `input.wang`，而本次
新增的语法（`import`、`class` 方法、赋值、`&&`/`||`、索引、转义、`as`、
属性）按设计在 eval 中应报错，无法用现有 eval 语义表达。因此不改
`runner.ps1`，改为新增 `tests/selfhost_selfparse.test.wang`：用内存源码
直接断言 token 扩展、`Node` 形状与 `parse_only` 摘要（含双跑确定性），
双端 3/3 PASS。

## 5. 词法/解析层新增面（均 parse-only）

- 词法：`&& || += -= *= /=`、`[ ] @ #`、`->` 已有；字符串解码
  `\n \t \r \0 \\ \" \{ \}`；`\u{...}` 与未知转义显式报错并带位置；
  任何不支持字符仍显式报错。
- 解析：`import [path] [as alias]`、`@version("1")`、`class`（字段 +
  `pub fn` 方法）、`struct`、`new X.Y { ... }`、`<...>` 类型参数跳过、
  `List<T>` / `Map<K,V>`、`var`、`return;`、`if/else if/else`、`while`、
  `fn ... -> T`、`as T`、`continue` / `break`、赋值 `= += -= *= /=`、
  方法链 `obj.m(args)`、索引 `xs[i]`、字符串字面量。
- 上述新节点/token 在 eval 中故意不支持；原 16 golden 与 4/8/8 测试
  证明原语义未变。

## 6. 离“真编译自举”还差什么

1. **代码生成**：AST/IR → 机器码的 lowering（当前只有宿主 Rust 编译器
   + Cranelift AOT，子集里没有 codegen）。
2. **链接与产物**：模块解析、符号解析、链接成可执行文件；本子集只有
   显式路径 flat merge 与 `use "...";` 文本包含，不是 Wang `import`。
3. **真 AOT 自举**：用子集编译器把**编译器自身**编译成 exe，再用它
   重建出 bit-identical 的二进制（stage-N 固定点）；目前只是把解释器
   `build-bin` 成 exe，不是编译编译器。
4. **完整类型系统**：静态类型检查、`int32/int64/string/bool/List<T>/
   Map<K,V>/any` 转换、`self` / trait / impl、泛型实例化；当前类型
   注解一律跳过，所有值统一为 `Value`。
5. **完整诊断面**：span 级错误、`check`/`test`、`.wanglib`、Wasm、热重载。

因此：`docs/selfhost.md` 与 `selfhost/README.md` 中“真编译器自举
`[blocked]`”的结论**继续成立**；本文件只把“解析层固定点”从 `[blocked]`
推进到“native 全四文件 / 解释器两文件”的**部分验证**状态，绝不扩大为
“编译器编译自身”。