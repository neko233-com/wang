# Verification

- Prior Windows VM and fresh self-linked PE ran the same race-free async probe. The caller self-cancelled in the first argument, and a pending Join in the next argument returned normally only in the PE. Baseline VM stdout was one `false` line; baseline PE stdout was `bad-continuation` followed by `false`.
- `tests/task-join-boundary.test.wang` covers caller cancellation against both pending and already-terminal targets (instance Join, static Task.Join and instance Await), plus the unaffected live-waiter case with a cancelled target.
- The CLI integration tests build `crates/wang-cli/tests/support/task_join_boundary.wang` in a fresh destination, require `bin-aot` plus PE retention, and prove identical exit 0, empty stderr, and exact stdout lines `false/true/false/true`; the two true values certify the worker Arc counts returned to their own backend baseline.
- The three new Wang cases and all five prior scoped-task cases passed separately in VM and Win64 Cranelift with zero unsupported. Four Rust CLI integration cases passed.
- An explicit hosted MSVC build of the same fixture exited 0 with the same four stdout lines. The wasm32 build was compile-checked only; no browser runtime result or nonblocking suspension is claimed. Strict OpenSpec passed 144/144.
