# Verification

NEKO233, Windows x64, offline installed MSVC Rust and locally generated native runtime. Baseline was exact local main `377b8ffda7fb7fe4b7ccd4b36bbe2c6338d029d6`.

Before the fix an ordinary check accepted `let printed:int32=read_buffer(); let later:memview=b"wang".View();`, whose helper called `later.Len()`. VM then reported `void has no methods`, and the compiled Win64 executable exited with `bytes: invalid buffer`. A four-module import diamond reproduced the same failure in both executors when right-side initialization reached the shared view before it was ready. Reversing the entry imports makes it ready and both print 4 under the current schedule. A deliberately early numeric global read continues to print 0 followed by 7.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_global_init_order --test f2_definite_initialization --test language --test hot_transactions` | 71 passed (6 order, 5 declaration, 54 language, 6 transaction) |
| `cargo build --locked --offline -j 3 -p wang-cli` and fixture format check | Passed |
| `wang test tests/f2-global-init-order.test.wang --strict` and `--native --strict` | 1 passed per backend, 0 failed/skipped/unsupported |
| Ordinary check and native build of the two early-memview probes | Both rejected before execution via E_GLOBAL_INIT_ORDER |
| Direct VM and native execution of numeric and valid diamond controls | Matched (0/7 and 4) |
| `openspec validate reject-premature-required-global-reads --strict --no-interactive` | Passed |

Regression covers transitive synchronous calls, method receivers, direct self/forward reads, existing scalar defaults, assignment-only destinations, dead boolean/empty-loop paths, correct detached-call argument evaluation, and actual source/module notes. Runtime order is unchanged. Dynamic dispatch, opaque effects, async lifetime and true dependency-first scheduling are separate; no whole-F2 guarantee.
