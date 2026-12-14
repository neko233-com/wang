# Verification

NEKO233 Windows x64, offline installed MSVC Rust and locally rebuilt Windows native runtime.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_float32_bitcasts --test f2_fixed_float32_column --test language --test stdlib_policy` | 80 passed (3 + 3 + 54 + 20) |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-float32-bitcasts.test.wang --check` and ordinary fixture check | Passed |
| `wang test tests/f2-float32-bitcasts.test.wang --strict` | 3 passed, 0 skipped/failed |
| `wang test tests/f2-float32-bitcasts.test.wang --native --strict` | 3 passed, 0 failed/unsupported |
| Native `build-bin --no-plugins --prune=math`, Math bitcast probe | Rejected, names both pruned Math module and Math.Float32ToBits reference |
| Native `build-bin --no-plugins --prune=math`, raw-only SoA probe | Built and printed 1069547520 |
| `openspec validate add-float32-bitcasts --strict --no-interactive` | Passed |

Rust tests reject wrong types, wide inputs, overflow and arity, inspect the real UInt and Float VM payloads, and verify denial at check and VM load while raw-only SoA is permitted. Both Wang backends verify signed zero, both signs of subnormal/infinity, maximum finite, canonical numeric NaN and survival of distinct raw NaN patterns, single operand evaluation, and integration with the fixed byte column. Numeric bitcasts remain explicit calls; the SoA library has no new Math dependency.

No shared C/runtime ABI or new IR, no platform host or generic packed-array signoff.
