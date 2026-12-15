# Foshan Windows verification: checked scalar direct calls

Measured integration: `e868c787fc81b31f9e87fa7dc8a612b286029405` (tree
`57e71856940d509e7e1baec488fe64d5a83dc220`). The docs change does not alter
product sources. The checked register graph, statement IR, direct-call backend
and fixture match the measured CFG lane. The only relevant `ir.rs` difference
from that lane is four PackedList module/re-export lines, identical to the
already measured `ed18e3efb5` and public `44478bad` blob
`fb48930a2df6887233fc33e3451581ecd67b31a3`.

## Compiler route (CLIF evidence, not a failing application run)

- `d5bd909d585d306148dcfa941dfeddf67197cd52`: filtered AOT library run
  `native_scalar_cfg_` was **4 passed, 1 failed**. The failing test entered its
  annotated fixture body without the normal compiler globals and stopped with
  `missing global slot m0::trace`. This was not a Wang runtime failure. Job
  PID 64432 returned 101 with both streams drained and natural Active=0.
  The original test artifact manifest under `native-scalar-cfg-calls-first-d5bd909d`
  is SHA-256 `A77774039E092E566527B4257C6FFD15EABC2E656494C48776AE56B02994A4C9`;
  original Job SHA-256 `4C92A8C02563F9AFD1DB2289994A8CAE45634350308DBDC087466CA9C9720DB3`.
- `8fddbc633a50d743e0c691815819bab601c086df`: the test-only correction asks the
  actual native preflight about the annotated case entry and still lowers the
  helper through the real compiler entry. Only
  `register_cfg::tests::native_scalar_cfg_calls_guard_each_test_result_before_its_successor`
  was rerun: **1 passed**, PID 66588, rc0, both EOF, natural Active=0. Receipt
  `native-scalar-cfg-calls-8fddbc63/receipt.json` SHA-256
  `5DDAD5F90A120F8904D2298224C7F23D57C57F9B3E9AB6E1DA3F6B6CB0B95B1A`.
- Taken together, the targeted CLIF checks identify the checked helper's native
  call target and ABI, ordered scalar arguments, the existing test-status
  branch before use of the placeholder result or successor evaluation, and
  ordinary structured fallback. They are not a single 5/5 run. No failing
  Wang program was executed to prove the status edge.

## One default CLI producer and six healthy consumers

One `cargo build --locked --offline -j2 -p wang-cli --bin wang` on the measured
integration produced the default CLI (PID 86984, rc0 in 43.809 s, both EOF,
natural Active=0). The build JSON records fresh non-test, zero-feature Core,
AOT and CLI units; this is not a Host or private worker test. The first evidence
wrapper stopped after successful Cargo because it incorrectly expected the
`cfg(test)` file `interp/owned_workers.rs` in the default Core depfile.
Postprocessing verified the actual `interp.rs`, `scheduler.rs` and native
`register_cfg.rs` dependencies and froze each unit's own Make depfile without
rebuilding. The old aggregate `debug/wang.d` remained byte-identical to ed18
and was not reused or recreated. The original Job, stdout and stderr remain
in `shared-direct-cfg-worker-e868c787fc` and are copied unchanged into the
unit-only bank below.

| Evidence | SHA-256 |
| --- | --- |
| `build.job.json` | `1E99F2DC807C5C8E8458AA958CB1F79D94D7E16418ADAF1D9DD66DAC746CB39F` |
| `build.out` / `build.err` | `2C3A724C2DFBAE06DCB08EF55121F62D7EF1BD2A81089E5F96EB2B0BEE01D106` / `55F6632C32CE8EF7DD094ECC9F24C18EBA1B4188495062E8E1A2A7AAB1933731` |
| `shared-direct-cfg-worker-unit-e868c787fc/receipt.partial.json` | `6C3C28AF1C4424426BABC1C15B46A66FAEDD27700B06CCD8D280BEF181FBE6B7` |
| Producer `artifacts.json` | `3B12CBE944BE219F8A5FE03B084FB4EBB11137540975EB6D4341C0FD0AE8C6B3` |
| Fresh CLI `wang.exe` | `1C4451C3D19025E8E78CADF76F234B09624D6AD7A5A7EF1B611A4EDB6E84746D` |
| Actual `wang_core.d` | `5DCC1BD908CF6B629F06B7EC27AEE14E9BC08F9786C64437AD0E1CA9F3C4768E` |
| Actual `wang_aot.d` | `625EBCE747093FEB51115EB4B1F2A14F953908D6831D36377E4404BC6C215EDE` |
| Actual `wang_cli.d` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| `native-cfg-calls-consumer-e868c787fc/receipt.json` | `86ABBF5E41F0A08C0174FD7CA5CFB1E5CA2E9C98779AA1B536306E6174211B22` |
| Consumer `artifacts.json` | `3834DAAF36F8CED77786B035425850F7A5942D8D881DEA013A5BD66FD321436B` |
| 712-byte source `tests/fixtures/shared-native-scalar-cfg-calls.wang` | `72A485F1A5A7D8E9347937F548E8110FE4B1AC2A9C12ACF0BC3A9DCBF3EFC871` |
| Isolated ABI 2 one-module archive `app.wanglib` | `41A1060495E8A00D1CCA93C4B116A5364BB8F95C7C3CAEAB8BC0503942EFEC7F` |
| AMD64 PE32+ `shared-native-scalar-cfg-calls.exe` | `8EB1F74D6E30BD00FD29939736C4BD2B6483BA21D5423D65373456664838A876` |
| PE `wang.pack.json` | `1E9C059C85CEC3AE238CA1D6B0EAF08DC54C7DBF7141FAA121ED1F932B90DBBA` |
| Three identical 12-byte stdout streams, `45\n12\n0\n123\n` | `8281F65814D9692890B3EF8A2D4FA380713EA6AF4ED80E046718290CB6F2D1DE` |

The scoped sequence was `wang run probe`, `wang build-lib probe -o app.wanglib`,
`wang run app.wanglib` with independent HOME and no loose Wang source or
manifest, a fresh independent `wang build probe --no-plugins -o native`, direct
PE launch, and `wang test one.test.wang shared_direct_call_order --native
--strict -j 1 -v --native-timeout-ms 10000`. Only the cold run printed the
ordinary install banner on stderr; the native case reported `1 passed,
0 failed, 0 unsupported`. All six pre-enrolled Jobs returned zero and both
EOF; PIDs 68232, 122764, 42636, 43872, 95908, 108896 all naturally reached
Active=0. Package, cold and PE processes transiently had Active=1 at root exit.
The separate healthy case is not dynamic coverage of the failure branch.

No public bytecode, archive, calling ABI or legacy fallback was replaced.
General calls, loops, ownership moves, other modes and platforms remain outside
this evidence. The Windows result does not close the full foundation IR contract.

## Scoped OpenSpec validation

`openspec validate execute-native-scalar-cfg-calls --strict` and
`openspec validate foundation --type spec --strict` both passed against the
final normative text. PIDs 78412 and 114280 each had rc0, two EOFs, and
natural Active=0. The change delta is byte-identical to the measured source;
the canonical call-free fallback now defers to other independently verified
graph rules rather than rejecting every possible call.

`native-cfg-calls-spec-e868c787fc/receipt.json` SHA-256
`4991BCB473AD94AA8AA6B46D36024DBE1B33EF06ABC3D99ABE969C62777C598D`.
Canonical foundation SHA-256
`D31881E0B99E74F99CDC91A03B922FE7312327B5A6900620737E73C6B3C22B0E`;
validated change delta SHA-256
`B906657C8A5C87F2DD94B4BB51F462118F4399CC2CCC105B2CAED050187F7539`.
