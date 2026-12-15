# Scoped Windows verification: one signed int64 range

Implementation `2a603763e2dea4038ccfa76fb56f0748409a2c1f` (tree
`749506cd2bf3f51793769c3b32d756c6028042df`), with test-only correction
`a27750eb7db1c563b232b5bf3da384cd78db00c2` (tree
`48e0f63c63c953f2a3e4bcfa0ea3f08d3ddaab12`). The correction leaves the
production portion of `crates/wang-aot/src/register_cfg.rs` byte-for-byte
unchanged (SHA-256
`795D793E986347690E0AFAFC659CAEBD9B63F383E43971C57A01AD59ACBF5494`)
and preserves the passed VM test. The committed fixture is
`tests/fixtures/shared-native-scalar-range.wang` (SHA-256
`D26B3313D78AE79A3A3D96814AE95AE9421634CBCE29B4234873DA3575BF601A`).

## What ran

- **First run, 1/3.** `cargo test --locked --offline -j2 -p wang-aot --lib --
  --test-threads=1 native_scalar_i64_range_`. The healthy fixture passed and
  recorded five actual VM register executions. Two compiler-test harness
  assertions failed: the CLIF invariant compared a forwarded SSA value
  directly to an entry parameter, and a fallback control was not reachable
  from the test compiler's ordinary entry. Compilation succeeded. PID 104160
  returned 101 with both EOFs, natural Active=0, and no forced cleanup.
- **Targeted retest, 2/2.** The initial re-entry was blocked by preflight
  before creating a Cargo Job. The authorized execution on `a27750eb` used
  the same filter with
  `--skip register_cfg::tests::native_scalar_i64_range_healthy_fixture_enters_the_vm_graph`.
  The two previous failures passed, with 111 filtered out. The tests check
  the actual ordinary compiler route, signed comparison, invariant limit
  through all SSA predecessors, exact cursor start/latch inputs,
  continue/break targets, the genuine body-edge cancel import and typed
  stop return, and structured fallback for excluded forms and modes.
  PID 92616 returned 0 in 10.033 seconds with both EOFs, natural Active=0,
  and no forced cleanup.

These are separately measured results, not a single 3/3 run. The tests
did not execute a cancelled or erroneous Wang program to establish the
native stop edge, and did not link or run a Wang PE.

## Evidence fingerprints

The receipt directory names are relative to the Foshan verification bank.

| Evidence | SHA-256 |
| --- | --- |
| `native-scalar-i64-range-2a603763/first-failure-artifacts.json` | `8E584E4CC0D5BC72A2B45737521EA41D922B9396CCCE2F1FCD56E29E8C0994E2` |
| First `i64-range.job.json` | `683B7DF39A70C191804D8339BA8AA372F14F91F4A4E515641F6852883AADCFA5` |
| First `wang_aot.exe` | `330A036C7A0C8A07250CE86D000FBEFC5FC301AB1DCA32164C29EAEADCBE3B1F` |
| `native-scalar-i64-range-a27750eb/receipt.json` | `DBC3B833C240A1200035AA33C7C9E80A37CBF4AECC45C95854989F29F158EF81` |
| Retest `artifacts.json` | `2CD48E7F9F4D8B8D8D543E27608DCC309FAA3982BDD69198AC5275BD84787D2B` |
| Retest `i64-range.job.json` | `81FC2FB08E4DAC45A3CD3B0006BB751E79844FB8770965615ADD40BB8505754C` |
| Retest `wang_aot.exe` | `043B1F5EFE0117824CBBD748DF6AB1C3C67ACCBB896C3FC6312B27B08A46E8B5` |
| Actual test unit `wang_aot.d`, identical bytes on both runs | `DD11F2333045215D7ACF7FF5EAABFE13F576DA451B6A2552CB989A906B7864E4` |

## Combined Windows source, cold archive, and native executable

Measured `8e601d37d704f4800e6c97424692ef7dd8d886e6` (tree
`e7f803442fefa37fde3a53763d6cbe94431a379a`). The frozen producer's one
default `wang-cli` build ran as PID 62536, rc0 in 28.138 seconds. It
drained both streams and naturally reached Active=0. The receipt points
to fresh compiler-artifact records and actual matching Core, AOT, and
CLI unit Make depfiles. The real fresh aggregate also matched; the
gate did not treat a stale aggregate as current. No consumer rebuilt
the CLI.

The bounded healthy sequence was `wang run probe`,
`wang build-lib probe -o app.wanglib`, `wang run app.wanglib` from a
separate directory and fresh HOME with loose entry source and manifest
absent, a fresh independent `wang build probe --no-plugins -o native`,
and direct execution of that AMD64 PE32+ image. The archive's one
embedded source matched the 577-byte fixture. All three application
stdout files were byte-identical at 29 bytes:
`-4\n0\n0\n4\n9223372036854775806\n`
(SHA-256 `08704FBE2C91C81BD2C6C76F4327E0165C750A26B0CE6FEB15BEB3A7F6F75FB3`).
Only the application cold path emitted the ordinary install banner on stderr.

The same gate then ran only
`openspec validate execute-native-scalar-i64-range --strict`; it passed.
PIDs 80384, 69160, 78416, 38396, 16536, and 76320 were enrolled before
execution, returned zero, reached both EOFs and naturally drained to
Active=0 without force. Archive, cold, PE, and strict transiently showed
Active=1 at root exit. Canonical foundation validation is tracked
separately on the combined documentation pin and was not rerun here.

| Evidence | SHA-256 |
| --- | --- |
| `shared-range-packed-shifts-8e601d37d7/receipt.json` | `AC3E736B2314FC4081D68B124ABA9D1F3338675C7A1B7A9C2FCEB6D89443E8CA` |
| Producer `artifacts.json` | `D52FA8FC948776CA2F3920F713F72AC17EB9C090F2C09AE7CF216CC749865F8F` |
| `wang.exe` | `2ACA4AA815F7C773CCF3DB224D48A1C8EDAC8947533EFDA8C25409C31DD15038` |
| Genuine fresh aggregate `wang.d` | `AF4531BE7938B545DD13CB2274E11BCB742060DE476F8CAB5FA8FE63D95BC4E6` |
| Core / AOT / CLI unit depfiles | `FD182DA1A65CB7CBD437A9DE446DF73FDC01C9FC59D19996DF1607B66FAC7EFC` / `EA56069B4A4E0141FE34DE7BFD2091B4A0F71C3CC5581149FA74D9410F2EDF87` / `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| `native-i64-range-consumer-8e601d37d7/receipt.json` | `924C0ACA6C36652743FD2C6871A82BDC3B6AC410681B59B5B204690957DDB6CF` |
| Consumer `artifacts.json` | `A20B1CC3FAC8A003E48CF87C02093DD2A7A42F34D29F71E2D5C3441D8984812E` |
| `isolated.json` | `B562541EB3B2FB1D1A9E1A52A6048FDB1BC0699DE343CBE9822F6C9F472E6425` |
| `app.wanglib` | `B5A012496A44DE34922C751608EA4892284D2F834732607FE95BB7F3B1ABA8AD` |
| `shared-native-scalar-range.exe` | `387A31A3FA0038DE7594A6657A2F1E51BED71254917A878882ED09C866238369` |
| `wang.pack.json` | `97C08F45C64ED32639742795074566D5047ECA4187CF4A644426331D4CBCFE12` |
| `cold.err` (89-byte install banner incl. LF) | `91135F60C497CDFA6F1DC34D8062FEBE3D2A5FF0E2A16A4AB50987575A1BF4C1` |
| `range-strict.job.json` | `7107A816011FBFDC974EEDBFE62A3D2C64C00BFC8ABFE6558D052BCFDF665E04` |

This closes the measured narrow Win64 range slice, not general loops,
arbitrary calls, runtime cancellation coverage, moving owners between
control-flow edges, other backends, or the full typed IR contract.
