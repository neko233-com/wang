
# selfhost — verifiable Wang-in-Wang subset interpreter

Status: **subset only, NOT a self-hosted Wang compiler.** No AOT, no
`build/selfhost/wang.exe`, no fixed-point stage-2/stage-3 bootstrap. It runs
small arithmetic scripts via the Rust-hosted `wang.exe` and is verified
against that same host on a golden corpus.

## What it implements

- `lexer.wang` — decimal integers, identifiers, `+ - * / ( ) = ;`, `let` /
  `return` keywords; whitespace skipped; unsupported characters error out.
- `parser.wang` — recursive descent for expressions (`+ -` lower precedence
  than `* /`, parentheses) plus `let name = expr;`, `return expr;` and
  bare expression statements. Expressions become flat RPN token lists.
- `eval.wang` — integer arithmetic (`int64`) and variables in a local
  `Map<string, int64>`; no globals, clock or randomness.
- `main.wang` — entry point: `os.args()` for the script path,
  `fs.read_text` to load it, prints one result line.

Value returned: the early `return` value, else the last bare expression.
A `let` statement alone yields no value (result starts at `0`).

## Run

From the Wang repository root (`target/debug/wang.exe` must exist):

```powershell
$w = ".\target\debug\wang.exe"
& $w check selfhost\main.wang
& $w run selfhost\main.wang -- selfhost\cases\case1_arith\input.wang   # 7
& $w run selfhost\main.wang -- selfhost\cases\case3_nested\input.wang # 18
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\runner.ps1"
```

Direct `& .\selfhost\runner.ps1` is blocked by this machine's PowerShell
execution policy; use the `-ExecutionPolicy Bypass` form.

## Golden corpus

Each `selfhost/cases/<name>/` holds:

- `input.wang` — subset program consumed by the selfhost interpreter.
- `host.wang` — equivalent full Wang program consumed by `wang run`
  (the same computation wrapped in `fn main() { io.println(...); }`).
- `expected.txt` — the single expected output line.

`runner.ps1` runs both representations of every case and requires
`selfhost == host == expected.txt` plus exit code 0 on both sides.
That is the cross-validation: identical observable stdout from the
Wang-in-Wang interpreter and the Rust-hosted compiler.

## Wang test suite

```powershell
$w = ".\target\debug\wang.exe"
& $w test tests\selfhost_gate.test.wang -j 1
& $w test tests\selfhost_gate.test.wang -j 1 --native
```

Tests call `parser.parse_program` / `eval.eval_program` directly on inline
sources. The native run passed all 4 tests with 0 unsupported.

## Verified evidence (2026-12-11, target/debug/wang.exe)

```text
wang check selfhost\main.wang
  -> ok: 6 module(s), 78 function(s), 5 struct(s)   [exit 0]

wang run selfhost\main.wang -- selfhost/cases/case1_arith/input.wang -> 7
wang run selfhost\main.wang -- selfhost/cases/case2_let/input.wang   -> 5
wang run selfhost\main.wang -- selfhost/cases/case3_nested/input.wang -> 18
wang run selfhost\main.wang -- selfhost/cases/case4_div/input.wang   -> 6

wang run selfhost/cases/case1_arith/host.wang -> 7
wang run selfhost/cases/case2_let/host.wang   -> 5
wang run selfhost/cases/case3_nested/host.wang -> 18
wang run selfhost/cases/case4_div/host.wang   -> 6

powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\runner.ps1"
  -> PASS case1_arith selfhost=7 host=7 expected=7
  -> PASS case2_let selfhost=5 host=5 expected=5
  -> PASS case3_nested selfhost=18 host=18 expected=18
  -> PASS case4_div selfhost=6 host=6 expected=6
  -> result: 4 passed, 0 failed, 4 total   [exit 0]

wang test tests\selfhost_gate.test.wang -j 1
  -> result: 4 passed, 0 skipped, 0 failed, 4 total   [exit 0]
wang test tests\selfhost_gate.test.wang -j 1 --native
  -> native: 4 passed, 0 failed, 0 unsupported, 1 file(s)   [exit 0]
```

## Explicitly missing (not a complete compiler)

- Functions, calls, parameters, closures, recursion.
- `if` / `else` / `while` / `for`, comparisons, booleans, logical ops.
- Types other than `int64`: no floats, strings-as-values, lists-as-values
  in the interpreted language, structs/classes, generics, casts.
- AOT / native backend of the interpreted program; no `build-bin`,
  `build-cpp`, `build-lib` for selfhost output.
- Modules / imports in the interpreted language; `import` here only wires
  the interpreter's own Wang source files together.
- Real compiler surfaces: `check`, diagnostics with spans, `test`, hot
  reload, `.wanglib`, Wasm, stdlib parity.
- No fixed-point (stage 2 == stage 3) self-host proof.
