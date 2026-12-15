# Windows validation: checked cold Range transfers

Measured source: `3076d40cdb6e5c06a82ba919cd42b15ca08af220`, tree `9b820ed805cd594bece7a88d112bc1e20fe0c621`, Windows x64. These were compiler checks on source text and proof state, not executions of the Wang fixtures.

## Focused checker gate

```text
cargo test --locked --offline -j2 -p wang-core --lib checker::initialization::root_proof::ranges::tests:: -- --test-threads=1
```

**7 passed, 0 failed, 160 filtered out.** The cases retain the previous `int64` range, normal return and cold-order witnesses. The new controls observe ordinary inferred `int32` empty, reversed, bounded and near-maximum ranges; the nearest checked break and continue through nested scopes; exact iteration spending; the later selected nominal method and its guard; and rollback when the proved range cannot finish. The true-gate and earlier-rank variants use only the checker. Nonliteral, over-budget and unproved effects still do not publish staged writes.

Cargo PID **68420**, start ticks **639329180450775951**, was enrolled BeforeExecution and exited **0** with both streams at EOF and natural Active=0. No job members had to be stopped. Both preflight and entry measured zero other Cargo roots; the independent warm target's N5 through N9 receipts were checked before and after. No native assets were copied or regenerated.

| Evidence | SHA-256 |
|---|---|
| `cold-range-flow-gate-3076d40c/gate.ps1` | `B7ECF9792B30719131FBCE520AE782AF5F5E9E54494175613FB9148B66C3B8A5` |
| `cold-range-flow-3076d40c/sha256.txt` | `1B9A79A7101DF1EFDFA42036E46520C91F115403CF30673EB55B4DF8C181E1D5` |
| Cargo's executed `wang_core-2f0902cb067af24b.exe` | `9FE136460583E924766D47AD6BBBA44F3D3636EAC20960CB830170BB2063EFE9` |
| Matching `wang_core-2f0902cb067af24b.d` | `21FCCA8033BA9759757955CE5EA6DC536AAA9F2E076D54F0E9592102D4A167F1` |

The index includes Cargo's exact argv and `Running unittests` image, original output, source pins and ownership status.

## Specification checks

| Scope | PID | Result |
|---|---:|---|
| `openspec validate prove-cold-range-loop-transfers --strict` | 61592 | Exit 0 |
| `openspec validate language-core --type spec --strict` | 110132 | Exit 0 |

Both strict jobs were enrolled BeforeExecution, reached EOF on both streams and exited with natural Active=0. `cold-range-flow-strict-3076d40c/sha256.txt` is SHA-256 `9C8F6D56F2E8BBAFDA0857F22EC00593EEB2C16D42B165D4DF4BEA1A1CB668F3`.

Scope remains the checker proof of literal signed `int32`/`int64` ranges with at most eight iterations per root and matching checked transfers. This is not VM or native parity evidence, an ABI change, or general nullability closure.
