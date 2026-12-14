## 1. Implement

- [x] Validate exact arity, typed carriers and the operation/order matrix on existing int64 and bool atomics.
- [x] Use actual VM orderings and ordered Windows MSVC native operations, including the fourth CAS operand and derived mismatch order.

## 2. NEKO233 Windows x64 evidence

- [x] `cargo test --locked --offline -p wang-cli --test checked_atomic_order`: 3/3, including real standalone PE execution, all existing eight typed operations and the order matrix, 16 concurrent publications, ordinary checker signature refusal, and wrapper failure before the tail. `cargo test --locked --offline -p wang-core --lib atomic_order_tests`: 1/1, all CAS failure-order pairs.
- [x] `wang test tests/checked-atomic-orders.test.wang --strict` and `--native --strict`: 4/4 each. Existing `tests/sync-notify.test.wang` and `crates/wang-core/stdlib/tests/sync.test.wang`: 14/14 each, zero native unsupported.
- [x] Exact baseline `0fe210b`: VM and standalone PE printed `true,true,47,true,true,true` for invalid/unknown order probes that modified atomic state. Fixed VM, standalone PE and existing explicit hosted MSVC override each print `false,false,11,false,false,false` for the same probe. The default PE import inspection showed only `kernel32.dll` and no atomic function imports.
- [x] Fresh Windows COFF via `scripts/build-aot-runtime.ps1 -Force` with MSVC 14.44; the C11 probe confirms direct native operations rather than a serialized emulation. Wang formatting, strict scoped OpenSpec and staged diff check passed.

No full stable gate, other native platform or clang-cl claims. No change to the hosted POSIX atomic runtime or expansion of public API.
