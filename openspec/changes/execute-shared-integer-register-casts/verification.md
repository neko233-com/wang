# Windows verification: explicit integer register casts

Measured source `9e3395b12e4c63da99241706e6ffe2cf4afb0889` (tree
`13fe889e3407a5b12ba3df19a40cae30466532be`), on public
`8b7e1be21c218f3d6a8b79c0b5ed78fc7477a338`. No syntax, VM scheduling,
Win64 ABI, archive, or runtime policy changed. The existing graph
verifier and both executors use the checked input and target kinds.

## Actual targeted Rust gate

On physical Foshan, one bounded offline locked `cargo test -j2 -p wang-core
-p wang-aot --lib` selected `scalar_integer_cast_` and
`native_scalar_cfg_keeps_normal_fallback_before_any_emission`, with
`--test-threads=1`. The first actual Cargo invocation passed **5 of 5**:

- `ir::register::tests::scalar_integer_cast_verifier_demands_assigned_integer_registers`
- `register_cfg::tests::scalar_integer_cast_native_branches_keep_the_written_narrow_width`
- `register_cfg::tests::scalar_integer_cast_static_fallback_retains_other_checked_conversion_paths`
- `register_cfg::tests::scalar_integer_cast_vm_selected_paths_preserve_signed_and_unsigned_words`
- `register_cfg::tests::native_scalar_cfg_keeps_normal_fallback_before_any_emission`

The actual native function-body compiler emitted the verified graph,
not just the same final result. In each selected arm, the test identifies
one I8 reduction from the correct parameter and the appropriate sign or
zero extension feeding that arm’s return. Both 64-bit direction changes
return the original word. The normal VM test observed four register
calls and the same checked widths and signedness. Unsupported contexts
are verified or compiled only; none of those samples were executed.

Core ran one test with 173 filtered out; AOT ran four with 115 filtered
out. Job PID 40208 was enrolled before execution, had no other heavy
root at admission, exited 0 in 34.010 seconds, drained both streams,
and naturally reached Active=0 with no forced cleanup.

Two earlier wrapper preflights started no Cargo or Job. The first held a
stale raw `interp.rs` pin from a different integration. A matching
public/candidate blob `4e86b62b9759ee0206a951bc426121746dde6490`
confirmed the correct raw SHA-256
`09D660D3D36BC2048DB2D83421B1E131FF3EEB19D9C1DFC3D3E3BDF3F5D7CB28`.
The second stopped at the existing cache-ownership guard; no product
test or compile failed. The original script SHA-256 is
`781940C2A48DB3A17ADA66B012950467A78D26A695EB5F2CC12789E97002272B`.
The one-pin repair is `3FDFBB87E2519DBA7C5101C450246EB60F61B03E9DA7365E930973F0E6E150B4`,
with audited static inputs `F3897F9BC7811D5EBC6B53F5BF8FEE39CE15B3C98E23B41D8888CFDFD8A0E0F8`.

| Evidence in `native-scalar-casts-9e3395b1` | SHA-256 |
| --- | --- |
| `receipt.json` | `23E62C927E22B90266A7DDA131061075207482D3B684E7C3F1D172BC25B3FE26` |
| `artifacts.json` | `46D7E3E85CCC48E34D3436B4804F0B3FD3FE470E8C66B9148AE2305FEA4F5CE1` |
| `integer-casts.job.json` | `886841103FD5F6DC4884C61B9FB661B40706A26FA89DE1F0DDB3EA1BBFEE0390` |
| `integer-casts.out` | `2B7D5FF4FBFBEE8588AAAE3ECDCC7F1CFA06ACDC57CF80FDA972C923220BC14D` |
| `integer-casts.err` | `5E34A08912E3FFFA72BD7AA7ECA222F9F307A3FCF766CC9EE37BB76854870B0E` |
| Actual Cargo unit `wang_core.exe` | `91919F381CB02405D02C10BD986D0E40322491E955ED562E48859CB614A45015` |
| Matching `wang_core.d` | `9B2568F8600CB25845916CB5F35244BE42FD47E38EEB08012386D3EBB53B7B87` |
| Actual Cargo unit `wang_aot.exe` | `2B9A7DFDCCD5FDB5718CB5B17607371EFF4296CA0C4642EBF1F49E5FD2E2DCDE` |
| Matching `wang_aot.d` | `FA2E4D94FE15F4367527469617A827386E411DBF971AB51D4351F4821FFAAB78` |

## Pending external Windows consumers

The healthy fixture `tests/fixtures/shared-native-scalar-casts.wang` is
639 bytes (SHA-256
`64DA77FBD742521783032925C841B08CF4569A1D58621B2CDF378886F2DE3348`).
Expected output is exactly `-126\n130\n-1\n18446744073709551615\n`,
33 bytes (SHA-256
`0FC9CBDE32464D255F36D6076B6BB76DD3FF0F70B348BEAD6776991A0052A585`).
Frozen CLI source execution, source-absent ABI 2 execution, a fresh
plugin-free Win64 PE and the scoped strict checks have not run here.
Contextual widening that would hide a written smaller cast, non-integer
operands, backedges, calls and numeric-failure edges retain existing
lowering. This is not a claim to the full shared IR contract.
