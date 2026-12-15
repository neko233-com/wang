# Cold source callback checks · Windows x64

Measured source `79c4d88f6e9408b9fd826c3f2dbcb1f0c23198be`, tree `edcaec48825862e5a5e7745e68ddc5b5188e322c`, directly after `dd9ab5c51c3ecba12595aedafb73c23c7d5a69c5`.

```
cargo test --locked --offline -j2 -p wang-core --test cold_source_callbacks --test global_query_aliases --message-format=json-render-diagnostics -- --test-threads=1
```

10 passed: five new tests and five existing alias checks, with no failures, ignored or filtered tests. Only the initialized Count/Map program executed. Its source VM selected an imported predicate through immutable global and local aliases and applied the separately aliased map function; exact output was `2\n41\n`.

Checker-only cases covered the actual reader behind an initialized alias; a not-ready callback operand, including with an empty receiver; holding a value without invoking it; skipped or absent callbacks; and the unchanged acceptance of a mutable callback with no source proof. The existing companion group also only checked source. No rejected program was executed.

Both physical preflights found zero other Cargo roots. The one bounded Cargo Job (PID 54548, 360 s) reused only the already verified private cache. The build's fresh compiler-artifact records identify the two test images and matching unit dep-info. Two further Jobs (PIDs 63808 and 54076, 20 s each) validated the change and canonical language-core spec with empty stderr. All three Jobs were enrolled before resume, returned actual exit 0, reached both EOFs and reached natural ActiveProcesses = 0 without forced cleanup.

| Frozen input or result | SHA-256 |
|---|---|
| `checker/initialization.rs` | `20BC4BD7B56ABE7FE7F3FB643DE21FEC58E4D87031DA6ED5B265291B054E87D4` |
| `checker/initialization/call_effects.rs` | `252FDB15652304FA7A2529AE45AED6333F45778157EE40CF8F6615B742DE4EC7` |
| `tests/cold_source_callbacks.rs` | `641040910BE1ABFD6C49584EE88EB8ABC66C4B4A65C5D0B793D6C4A351CEF969` |
| New test image | `8BE25D2812EEC5DCD17C5317C6EED1E0C32D7F6998DBC2EBE3555B6D731AC482` |
| New test dep-info | `0CBD14F4C69738FB53A2407AD1F90F7AA3EDFD9051D8A2F1E336064E11856EAD` |
| Existing alias test image | `CCF8BA3366C5ED5166D0489115AB0625CF6E669C71DF64483C533D3E8FA59978` |
| Existing alias test dep-info | `029DCA23E6687A813CA5434FAD969B1E10C32F204137FACA5259EF0F49FFEE68` |
| Cargo stdout | `08177C3CDA76B9C3C6638B9743C10FBB427BFACA9830195AD8A552AA2EF67C72` |
| Cargo stderr | `7AD7DF6A8428F1DC5863B298CED9811A198E0B748F541D87D094FD0354DAE961` |
| `cold-source-callback-79c4d88f/sha256.txt` | `7064D3434FF7BB7814FE972641BE3795AF3080E73C1497313DFD29B224082C21` |
| `openspec validate check-cold-source-callbacks --strict` stdout | `E552C80CD3C4CB27640FBEEDE4C736700E5B8FCE7727D90AA9DEE29276F17CD7` |
| `openspec validate language-core --type spec --strict` stdout | `C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F` |
| `cold-source-callback-strict-79c4d88f/sha256.txt` | `11D03C01C5A247CBFD5B79D5832115B3B67150DDBF834D49948343DC3F689CA6` |

This checks the first stage of source-owned callback analysis, not unknown-call effects, native callback admission, reflection, cold archive or full nullability.
