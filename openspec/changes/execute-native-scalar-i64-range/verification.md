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

## Pending

The combined default CLI still needs its own healthy source, source-free
ABI 2 archive, and fresh default self-linked Win64 executable gate. The
fixture's intended 29-byte stdout is
`-4\n0\n0\n4\n9223372036854775806\n`
(SHA-256 `08704FBE2C91C81BD2C6C76F4327E0165C750A26B0CE6FEB15BEB3A7F6F75FB3`).
Scoped strict validation and broader portability are not claimed here.
