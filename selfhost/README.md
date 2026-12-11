# selfhost — verifiable Wang-in-Wang subset interpreter

Status: **subset interpreter, NOT a self-hosted Wang compiler.** No
`build/selfhost/wang.exe`, no AOT of the interpreted source. A stage-1/2
bootstrap-identity fixed point IS verified (16/16 goldens; stage1 hosted
interpreter == stage2 native AOT == full-Wang host == expected), plus a
stage-3 meta-interpretation identity (case10). True compiler self-hosting
(stage-N bit-identical rebuild of the compiler's own full-Wang source) remains
`[blocked]` by subset-vs-Wang language mismatch. Full contract:
[`docs/selfhost.md`](../docs/selfhost.md).

## What it implements

- `lexer.wang` — integers, string literals (escape-free subset), identifiers,
  `+ - * / ( ) { } = ; , < > <= >= == != ! : . ->`, `//` comments; explicit error
  on unsupported characters.
- `parser.wang` — `let`/`var` (optional type annotation), `return`, `if`/`else`,
  bounded `while`, typed `fn` params/return, `struct` definitions, `new` literals,
  field access, `list.new()/map.new()` and method calls, strings, comparisons,
  precedence, parentheses → `Node` tree with flat RPN expressions.
- `eval.wang` — pure `(program, env) -> value` evaluation over a tagged `Value`
  (int64/string/list/map/struct); only local `Map`/`List`, step budget (100,000
  default), call depth cap 8, no globals, no clock, no randomness. Public
  `eval_program` still returns `int64`; `Flow` adds `val: Value`.
- `modules.wang` — explicit-path source merge and `use "relative.wang";`
  text-level includes (depth cap 8). Not Wang's real import semantics.
- `main.wang` — `os.args()` → load/merge → parse → eval → one result line.

Values: early `return` value, else last executed bare expression; `let`-only
programs produce `0`. Strings concat with `+`, compare with `==`/`!=`, and are
truthy when non-empty. List/map containers are reference values mutated in place.
Details and boundaries: [`../docs/selfhost-grammar.md`](../docs/selfhost-grammar.md). Conditions: `0` false, nonzero true. Functions see only
their parameters; top-level `fn`s are hoisted; no recursion/closures.

## Run

From the Wang repository root (`target/debug/wang.exe` required):

```powershell
$w = ".\target\debug\wang.exe"
& $w check selfhost\main.wang
& $w run selfhost\main.wang -- selfhost\cases\case7_func\input.wang   # 14
& $w run selfhost\main.wang -- selfhost\cases\case9_module\input.wang # 21
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\runner.ps1"
```

Direct `& .\selfhost\runner.ps1` is blocked by this machine's execution
policy; use `-ExecutionPolicy Bypass`.

Fixed-point / collector / logging gates (all read-only except temp files):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\stage_fixedpoint.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\collector_logging.ps1"
```

`stage_fixedpoint.ps1` builds native AOT of `main.wang` and asserts, for every
golden case, `stage1 (Rust-hosted) == stage2 (native AOT) == host == expected`,
then re-runs the meta case for stage-3 identity. `collector_logging.ps1` runs a
real pinned-clock logging fixture in both backends and byte-compares SHA256,
plus repeated `gc.wang` runs.

## Golden corpus

Each `selfhost/cases/<name>/` has `input.wang` (subset), `host.wang`
(equivalent full Wang program), `expected.txt`. `runner.ps1` requires
`selfhost == host == expected` and exit 0 on both sides.

| Case | Feature | Result |
|---|---|---|
| case1_arith | arithmetic | 7 |
| case2_let | let variables | 5 |
| case3_nested | parentheses | 18 |
| case4_div | division | 6 |
| case5_ifelse | if/else + comparisons | 14 |
| case6_while | bounded while | 10 |
| case7_func | fn + call + return | 14 |
| case8_nested_call | nested calls (depth 2) | 25 |
| case9_module | `use` text include | 21 |
| case10_meta_interp | stage-3 meta-interpreter (decodes a core-instruction tape) | 14 |
| case11_string | strings: concat/compare/function arg | 2 |
| case12_var_typed | `var` + type annotations | 12 |
| case13_struct | `struct` + fields | 7 |
| case14_list | `list.new/push/get/len` | 12 |
| case15_map | `map.new/set/get/has` | 16 |
| case16_combined | struct with list/map + typed fn | 12 |

Step-budget overflow, merge purity and comparison operators are covered by
in-memory tests instead (a non-terminating host program cannot be a golden).

## Test suites

```powershell
& $w test tests\selfhost_gate.test.wang -j 1
& $w test tests\selfhost_gate.test.wang -j 1 --native
& $w test tests\selfhost_extended.test.wang -j 1
& $w test tests\selfhost_extended.test.wang -j 1 --native
& $w test tests\selfhost_grammar.test.wang -j 1
& $w test tests\selfhost_grammar.test.wang -j 1 --native
```

Result: 4 + 8 + 8 tests PASS in both interpreter and native (2026-12-11).

## Acceptance gates

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\zero_gc.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\prune_modules.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\collector_logging.ps1"
```

All three PASS as of 2026-12-11. Details, including unverified items, in
`selfhost/gates/README.md` and `selfhost/gates/collector_logging.md`.

## Explicitly not implemented

Real compiler surfaces (`check` diagnostics with spans, `test`, `.wanglib`,
Wasm, hot reload), `break`/`continue`, unary minus, chained comparisons,
floats, real `class` methods/`self`, closures/recursion, generics, assignment
statements, string relational comparison, indexed access `xs[i]`, real `import`,
AOT of interpreted programs, and any fixed-point self-host proof. Module support is
explicit-path flat merge plus text includes, not Wang `import` semantics.