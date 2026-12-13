# selfhost parse-only bootstrap（解析层自举固定点）

状态：**parse-only fixed point（22 文件跨后端一致），不是编译器自举。**

本文件定义并实测一个可验证的“解析层自举固定点”：纯 Wang 写的
`selfhost/lexer.wang` + `selfhost/parser.wang` 能对 `selfhost/` 下选定的 22 个
源文件做 tokenize + parse，并由 `selfhost/parse_only.wang` 输出确定性
AST 摘要。**它不 eval，不产出可执行文件，不产生 bit-identical 的编译器
重建。** [子集编译器的重建](selfhost-compiler.md)另有门禁。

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
  ASCII 表中的下标，表外用 255；末尾 `% 2^32`）。摘要运算本身不按 UTF-8 字节计算。
  词法器先用 `Split("")` 创建字符数组，避免在每个下标重扫源字符串；自举 C 运行时按 UTF-8 标量边界单次扫描。

“固定点”指：`selfhost` 的 Wang 解析代码能读回 `selfhost` 的 Wang 源码，
且在两个后端上得到**同一份字节输出**。它不是“编译器编译自身”：没有
codegen、没有链接、没有 AOT、没有类型检查，`S` 只是 AST 的形状摘要。

## 2. 实测摘要（2026-12-13）

Windows x64 上宿主 VM 与 Cranelift native 对下列 22 个文件的摘要逐字节一致，SHA-256 为 `79a530c2e51201ad7597e4eb5e51b8cca23c038054621e2912313bb64387de2a`。通过第三代编译器构建的自解析工具在 Windows x64、Kiri Linux x86_64 均得到相同摘要；不包括 macOS。早期 MSVC debug CLI 的 1 MiB 主栈无法解析嵌套较深的 parser 与 eval 文件；现为 64 位 MSVC CLI 预留 64 MiB 主栈，初始提交仍为 4 KiB。没有改变 VM 的调用深度限制。

| 文件 | tokens | stmts | funcs | structs | strings | strhash |
|---|---:|---:|---:|---:|---:|---:|
| lexer.wang | 2349 | 238 | 28 | 1 | 101 | 3020624288 |
| parser.wang | 5466 | 517 | 16 | 2 | 186 | 3120593752 |
| eval.wang | 4400 | 406 | 21 | 3 | 84 | 3355264498 |
| modules.wang | 439 | 46 | 6 | 0 | 14 | 488623995 |
| main.wang | 179 | 22 | 1 | 0 | 5 | 3564233385 |
| parse_only.wang | 917 | 94 | 13 | 0 | 13 | 3705915575 |
| compile.wang | 426 | 39 | 1 | 0 | 29 | 13624675 |
| front/graph.wang | 2052 | 179 | 12 | 3 | 65 | 3574280215 |
| front/symbols.wang | 3781 | 281 | 16 | 3 | 142 | 2657977386 |
| front/ir.wang | 844 | 62 | 6 | 4 | 42 | 2796832755 |
| front/check.wang | 11208 | 924 | 34 | 2 | 517 | 3572601815 |
| back/c.wang | 6355 | 566 | 21 | 1 | 555 | 2456341864 |
| front/intrinsics.wang | 3499 | 547 | 9 | 0 | 571 | 2845658864 |
| back/runtime.wang | 1142 | 151 | 19 | 0 | 132 | 1715218783 |
| front/manifest.wang | 2261 | 220 | 20 | 4 | 119 | 2128844366 |
| back/json.wang | 771 | 88 | 21 | 0 | 63 | 2837025900 |
| back/codec.wang | 287 | 33 | 6 | 0 | 29 | 3687896938 |
| back/network.wang | 667 | 74 | 8 | 0 | 69 | 3634457466 |
| back/server.wang | 156 | 20 | 4 | 0 | 12 | 815899444 |
| back/parallel.wang | 438 | 60 | 15 | 0 | 33 | 4280432388 |
| back/host.wang | 1228 | 132 | 23 | 0 | 113 | 3866442203 |
| back/process.wang | 113 | 18 | 9 | 0 | 11 | 563482819 |

## 3. 复现

```powershell
cargo build -p wang-cli
pwsh -NoProfile -File ./selfhost/gates/stage_fixedpoint.ps1 -WangBin ./target/debug/wang.exe
```

Windows 门禁比较 17 个求值样例、元解释器重复运行、求值与文件图的拒绝用例和 22 份解析摘要。解析只验证 AST 形状与字符串摘要，不是 AST 等价性证明。子集求值器支持可写变量、取余、负号、逻辑非及最近循环的跳转；完整 import、类方法、索引和逻辑短路仍不属于该求值范围。

### 3.1 自举前端文件图

`selfhost/front/graph.wang` 使用 Wang 解析器生成的顶层 import 节点，不扫描文本，也不执行导入文件。文件名默认取 stem，可用 `as` 覆盖。当前支持 ASCII 别名；`resolve` 对单一 `.wang` 入口只记录命名包绑定。`resolve_project` 可从清单或目录读取本地 path 依赖，按包根解析别名并继承根模块策略，见[离线工程](selfhost-compiler.md#离线工程与依赖)。`resolve_linked` 可将显式映射的包作为普通 Wang 源文件纳入同一图，不下载依赖，也不根据包名搜索磁盘。以 `fs` 沙箱规范路径为键，显式栈按声明顺序遍历，先依赖后使用者。各节点保留原 AST、文件和包的别名表，重复文件只解析一次；循环、重复或无效别名、文件缺失均以非零退出，图完成前不打印路径。

```powershell
$w = (Resolve-Path target/debug/wang.exe).Path
& $w run selfhost/front/graph.wang -- selfhost/main.wang
& $w test tests/selfhost_graph.test.wang --strict
& $w test tests/selfhost_graph.test.wang --strict --native
```

Windows x64 与 Linux x86_64 的解释器及原生产物都按 `lexer → parser → eval → modules → main` 输出。本次在 Windows 上以图构建器本身为输入得到 `modules → lexer → parser → manifest → graph`。这验证了依赖边和顺序，不是导出符号解析、类型检查或自编译。

## 4. 与编译器重建的区别

`stage_fixedpoint.ps1` 不测代码生成。独立的 [compile.ps1](selfhost-compiler.md) 验证三代子集编译器重建、生成程序和错误行为，并通过临时修改源码检查下一代行为是否改变。完整诊断、`check`/`test`、`.wanglib`、Wasm 与热重载等宿主能力尚未移植。
