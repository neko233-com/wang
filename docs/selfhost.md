# selfhost — verifiable Wang-in-Wang subset interpreter

Status: **subset interpreter, NOT a self-hosted Wang compiler.** It parses and
evaluates a small integer language written in Wang, hosted by the Rust
`wang.exe`. No AOT of the interpreted program. Verified fixed points are the
bootstrap identity (stage 1 interpreted == stage 2 native AOT == full-Wang
host, 10/10 goldens) and a stage-3 meta-interpretation identity (case10).
True compiler self-hosting is `[blocked]` — see section below.

Owner lane: `selfhost/**`, `tests/selfhost_gate.test.wang`,
`tests/selfhost_extended.test.wang`, `docs/selfhost.md`. No `crates/` edits.

## Subset grammar

```text
program   := stmt*
stmt      := "let" IDENT "=" expr ";"
           | "return" expr ";"
           | "if" "(" expr ")" block [ "else" block ]
           | "while" "(" expr ")" block
           | "fn" IDENT "(" [ IDENT { "," IDENT } ] ")" block
           | expr [ ";" ]
block     := "{" stmt* "}"
expr      := add [ cmp add ]                  # one comparison, not chainable
add       := mul { ("+" | "-") mul }
mul       := factor { ("*" | "/") factor }
factor    := INT | IDENT [ "(" [ expr { "," expr } ] ")" ] | "(" expr ")"
```

Lexer: decimal integers, identifiers, `+ - * / ( ) { } = ; , < > <= >= == != !`.
`//` line comments and whitespace are skipped. Any other character is a hard
error. Keywords are lexed as identifiers and recognised by the parser.

`lexer.wang` token kinds: 1 number, 2 identifier, 3 symbol, 4 EOF, 5 call.
Call tokens carry arity in `Token.aux`. Expressions compile to flat RPN token
lists; blocks are `List<Node>`.

## Semantics and explicit boundaries

- Values are `int64`. Comparisons yield `1` / `0`; conditions treat `0` as
  false and any nonzero as true. No `bool`, strings, lists or structs inside
  the interpreted language.
- `let` rebinds in the current explicit `Map<string, int64>` environment
  (no block scoping). There is no assignment statement; use `let` again.
- Top-level `fn` nodes are hoisted into an explicit `Map<string, Node>`.
  Duplicate names are rejected. Functions see **only their parameters** —
  no closure over top-level `let` bindings, no globals.
- No recursion: call depth is capped at 8 (`f(g(1))` is fine); exceeding it is
  a hard error. Arity mismatch is a hard error.
- Every statement, expression token and loop iteration consumes one step.
  `eval_program` uses a 100,000-step budget; `eval_program_ex(stmts, limit)`
  exposes `Flow.overflow` for limit testing. Non-termination fails
  deterministically instead of hanging. No wall clock, no randomness.
- The observable result is the value of the last executed bare expression
  (including one inside `if` / `while`) or the early `return` value. A program
  with only `let`s yields `0`.
- Not supported: `break`, `continue`, unary minus, `&&` / `||`, chained
  comparisons, floats, strings-as-values, casts, structs/methods, closures,
  AOT of the interpreted source, real compiler diagnostics/spans, `test`,
  `.wanglib`, Wasm.

### Module / import model (minimal, NOT Wang import)

- `wang run selfhost/main.wang -- <a.wang> [<b.wang> ...]` reads every path
  explicitly and concatenates sources in argument order via
  `modules.merge_sources`. No package root, no dependency graph, no symbol
  resolution, no namespace — one flat program. Duplicate declarations are
  only caught for function names.
- A line of the form `use "relative.wang";` is a **text-level include**,
  expanded against the including file's directory by
  `modules.resolve_includes`. Depth is capped at 8; cycles hit that cap.
  There is no import alias, no visibility rule, no caching, and no checking
  that the included file matches any Wang import contract.
- This is deliberately different from Wang's `import "x.wang" as x;`, which
  the host compiler implements (loader, policy, module graph). Do not report
  this subset as "import implemented".

## Files

| File | Role |
|---|---|
| `selfhost/lexer.wang` | tokens, symbols, `//` comments |
| `selfhost/parser.wang` | `Node` AST, recursive descent, RPN expressions |
| `selfhost/eval.wang` | `Flow`, bounded pure eval, explicit env/func Maps |
| `selfhost/modules.wang` | merge, `use` include expansion, path loading |
| `selfhost/main.wang` | CLI entry (`Os.Args()` → load → parse → eval → print) |
| `selfhost/cases/case1..9` | golden corpus (input / host / expected) |
| `selfhost/runner.ps1` | selfhost == host == expected comparator |
| `tests/selfhost_gate.test.wang` | original 4 in-memory tests |
| `tests/selfhost_extended.test.wang` | 8 in-memory tests for new features |
| `selfhost/gates/` | acceptance scripts + read-only survey |

## Verification (2026-12-11, `target/debug/wang.exe`)

```powershell
$w = ".\target\debug\wang.exe"

& $w check selfhost\main.wang
# ok: 7 module(s), 99 function(s), 7 struct(s)   [exit 0]

& $w test tests\selfhost_gate.test.wang -j 1
# result: 4 passed, 0 skipped, 0 failed, 4 total
& $w test tests\selfhost_gate.test.wang -j 1 --native
# native: 4 passed, 0 failed, 0 unsupported, 1 file(s)

& $w test tests\selfhost_extended.test.wang -j 1
# result: 8 passed, 0 skipped, 0 failed, 8 total
& $w test tests\selfhost_extended.test.wang -j 1 --native
# native: 8 passed, 0 failed, 0 unsupported, 1 file(s)

powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\runner.ps1"
# PASS case1_arith 7 / case2_let 5 / case3_nested 18 / case4_div 6
# PASS case5_ifelse 14 / case6_while 10 / case7_func 14
# PASS case8_nested_call 25 / case9_module 21
# result: 9 passed, 0 failed, 9 total
```

Every new feature has a golden where the three outputs agree byte for byte:
if/else + comparisons → `case5`; while → `case6`; fn/call/return → `case7`;
nested calls → `case8`; module include → `case9`. Step-budget overflow and
`merge_sources` purity are covered by in-memory tests (a hanging host program
cannot be a golden).

### AOT / 0-GC evidence

```powershell
& $w build-bin selfhost\main.wang -o $env:TEMP\selfhost-aot `
    --backend native --no-plugins
# wang-aot: wrote ...\main.exe (7 module(s), plugins off)

& "$env:TEMP\selfhost-aot\main.exe" selfhost\cases\case9_module\input.wang
# 21
```

`main()` takes no parameters (AOT entry rule); all input comes from
`Os.Args()`. Interpreter sources contain no top-level `var` / `let`; every
mutable object is a local `Map`/`List` threaded through parameters. Three
fresh native processes plus one interpreter run agree on six cases. Script:
`selfhost/gates/zero_gc.ps1` → PASS.

### Prune / module-gating evidence

`selfhost/gates/prune_modules.ps1` → PASS:

- `os_user.wang` (references `os`) builds with `2 module(s)`;
  `main.wang` with `--prune=os` builds with `1 module(s)`.
- `os_user.wang --prune=os` fails at build time:
  `AOT: module 'os' is pruned ... reachable function 'm1::args' cannot be linked`.
- `json_user.wang --prune=json` fails:
  `builtin module 'json' is pruned ... reference to 'Json.Parse' cannot be compiled`.
- `check json_user.wang --profile nojson` → `[E_MODULE_DENIED]` with span.
- Artifact sizes: keep 126,976 B vs pruned 125,952 B (delta 1,024 B).

Symbol-level artifact proof is **未验证**: the final Cranelift PE exposes no
`wang_m<id>_<fn>` symbols or Wang-side `os_args` strings, so module count and
compile-time refusal are the only solid evidence here. `M5` remains `[partial]`
in `agent-rule/specs/module-gating/spec.md`.

### Collector / logging

See `selfhost/gates/collector_logging.md` and
`selfhost/gates/collector_logging.ps1`. Summary: collector removal verified
(`rg` 0 hits, `gc.wang` runs); logging suite 5/5 on interpreter and native;
`info_fields`/`event` key order and native fields are `[partial]`/`[planned]`.

## Known gaps

1. No fixed-point self-host proof; no `build/selfhost/wang.exe`.
2. No function recursion, closures, block scoping, break/continue, unary
   minus or chained comparisons in the subset.
3. Module support is explicit-path flat merge plus text include, not real
   Wang import semantics.
4. Step budget is a hard limit, not an incremental scheduler or fuel API.
5. `M5` symbol-level prune proof and collector/log long-term items are
   `[planned]` / 未验证 as recorded above.
## Stage model and fixed-point gates (2026-12-11)

| Stage | Meaning | Status |
|---|---|---|
| 0 | Subset-language golden programs (10 cases) | done |
| 1 | Rust `wang.exe` hosting `selfhost/main.wang`, interpreting a case | done |
| 2 | `wang build-bin selfhost/main.wang --backend native`, same cases | done |
| FP-1 | stage1 == stage2 == host.wang == expected, all 10 cases | done (`selfhost/gates/stage_fixedpoint.ps1`) |
| FP-2 / stage 3 | a subset-language meta-interpreter (`case10_meta_interp`) decodes and runs a core-instruction tape; stage1/stage2 agree and double-run is stable | done |
| stage N compiler fixed point | compiler compiles its own full-Wang source to a binary that rebuilds it bit-identically | `[blocked]` — subset grammar has no `import`/struct/`var`/`List`, so it cannot parse `selfhost/*.wang`; language mismatch, not an untested gate |

Core-instruction encoding (case10): 2 decimal digits per instruction,
least-significant instruction first; `op = ins/10`, `arg = ins - (ins/10)*10`
(the subset has no `%`). Ops 0=PUSH, 1=ADD, 2=SUB, 3=MUL, 4=DIV, 9=HALT.
Tape `99321403` computes `(3+4)*2 = 14`.

Observed: `FP-1 bootstrap identity: 10/10`, `FP-2 meta-interpretation identity + double run [14]`, gate `PASS`.

## Collector / logging acceptance (2026-12-11)

`selfhost/gates/collector_logging.ps1` now runs real commands, not only a source
survey:

- interpreter logging fixture double run → identical SHA256
  `8851CC65D907853EA9392B9AD142A2858A42B79ADBDBE6DB35D93E7FA08598F7`;
- native AOT build of the same fixture → same SHA256 (cross-backend byte identity);
- `log.test.wang` 5/5 interpreter and 5/5 native;
- repeated `wang run examples/gc.wang` → identical output
  `reachable children=1 | plain len=2`; legacy collector symbols absent from
  `crates/` (0 hits).

Gaps remain explicitly `[partial]`/`[planned]`: structured-field key order,
native `info_fields`/`event` (no fields handle in `wang_log_record`), cycle
reclamation (leak-by-design), ownership/arena and `--gc=off`.
