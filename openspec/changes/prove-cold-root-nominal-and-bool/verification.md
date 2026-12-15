# Windows cold-root proof verification

Measured Windows x64 source: `6ff8640da75bcc297d873b9ec55439bcf5f5e658`, tree `00748b224539cc2fb0ae8bfd5dff47f15ae08bbf`. No Wang program was executed. This gate measures the checked proof and diagnostics, not VM/native execution or a new policy for opaque initializers.

## Scope

One build-only job:

`cargo test --locked --offline -j2 -p wang-core --no-run --lib --test cold_root_facts --test global_interface_store --message-format=json-render-diagnostics`

The cases ran from the three frozen images identified by that command's current Cargo JSON, source manifest and matching dependency files. Each used `--test-threads=1`:

| Image | Actual result | What it establishes |
|---|---:|---|
| `wang_core`, filter `checker::initialization::root_proof::tests::` | 2 passed; 152 filtered | All three existing healthy shapes commit the selected nominal class, visit `Conditional.sample` and record the proved false branch; an opaque earlier root does not yield that trace or resume the supplemental proof. |
| `cold_root_facts` | 2 passed | The three true alternatives each get one `E_GLOBAL_INIT_ORDER` on `inspect()`, pointing to `Conditional.sample` and the unready `later`. A second check discriminates equal-spelled immutable Booleans in different modules and independently admits the case with the required global ranked earlier. |
| `global_interface_store` | 5 passed | Existing concrete receiver, receiver read order, independent slot, lexical shadow, short-circuit and opaque-prefix behavior remain guarded by checker-only tests. |

## Evidence

- `cold-root-facts-gate-6ff8640d/gate.ps1`: SHA-256 `B1461D39C760CA170C25148595857B25ED947972B30F9EA8D6D5E64E18637CE7`.
- `cold-root-facts-6ff8640d/sha256.txt`: SHA-256 `323966AF8484FF56200484DFDB02AD2B2FBEE135981BD65C6372352A7E0E8871`. The index records the exact source hashes, Cargo argv/JSON, job statuses, raw stdout and stderr, and frozen image/dependency pairs. Other Cargo roots measured zero before the one build. The warm target's prior proof receipts were verified before and after.
- Four build/test jobs exited zero with both streams at EOF and reached natural Active=0 without stopping any process. The final integration's first root-exit snapshot was 1 and reached zero before cleanup.
- Strict OpenSpec validation passed for `prove-cold-root-nominal-and-bool` and `language-core --type spec`, two independent zero exits with both streams at EOF and natural Active=0. `cold-root-facts-strict-6ff8640d/sha256.txt`: SHA-256 `3790CC3E541EA6664D28AAA7B6801777E57B48216268166B9C19025B7F1487FF`.

| Frozen artifact stem | Image SHA-256 | Real `.d` SHA-256 |
|---|---|---|
| `wang_core-2f0902cb067af24b` | `530367425F0584973ED8E058669DC083EC8195F1472DA65423D27A9289A31762` | `7EC6204B0FCC2A4B33200F445BFD98210F54AE8ADACC2BCD0989F25E72A46277` |
| `cold_root_facts-360f221c4e6fe0c7` | `CEA6C2A0D2214124A3F6105CABC2579BF16CA13CD3CE08A0B05A8E29345AC3F9` | `931B561D642F722D99B3918746312716DB686F9ACBE4C9D0F0767C0CBC12781C` |
| `global_interface_store-6ff97ac45456de8f` | `7DB0779BF0654CD132151DF72A41352F34ED53483F7E548B3E054353EFE7EF68` | `994DF1C92FDB7E0133645BED474D36FA9AE733AACB2145D7AACF5D6FE78C6219` |

The supplemental proof only adds confirmed premature reads. It does not infer facts across unproved control, calls, effects, escape or recursion, and does not prove that opaque cases are safe. General initializer handling and any ABI/runtime behavior were outside this gate.
