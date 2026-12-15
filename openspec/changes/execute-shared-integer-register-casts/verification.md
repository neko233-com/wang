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

## Actual W68 external Windows consumers

The pending checks above subsequently passed in the first external gate
on physical Foshan, using the frozen default CLI from `af424038e6ff1bead72aae86dd0700e74402ddf2`
(tree `7563371d51518d7f4d367aee1400989f4609eb24`). The five Cast product files,
fixture and change specification matched the measured source. The shared
producer bank `shared-packed-pair-host-af424038e6` retained its CLI and
actual CLI/AOT/Core unit depfiles, a fresh aggregate depfile and the four
embedded AMD64 Windows runtime objects. Producer PID 93120 exited 0 and
naturally drained. The host artifact was not opened or used by this gate.

| Producer evidence | SHA-256 |
| --- | --- |
| `wang.exe` | `DBCB35E250B98DAEE30E38927F4DF13A1B22038A10CB9C387F4C0416832A8C82` |
| `receipt.json` | `DB33B84937C59545454F554A1B49DACD0B956926B14B28FB9C279FC156E1C9C7` |
| `artifacts.json` | `B8B553191D22E73C293D62DF23F7794AB220C90F84267E97CE64BA1D78B745DD` |
| Fresh aggregate `wang.d` | `1D870B59301131BEAB8C222EC5A68A1E9D91A659D301E291DE75DE4516B8EEFA` |

Source execution, cold ABI 2 execution and direct Win64 PE execution all
printed exactly `-126\n130\n-1\n18446744073709551615\n`, 33 bytes (SHA-256
`0FC9CBDE32464D255F36D6076B6BB76DD3FF0F70B348BEAD6776991A0052A585`).
The ordinary archive had exactly one byte-identical `src/main.wang`, and
both `links` and `required` were empty JSON arrays. This fixture has no
imported package or qualifying typed intrinsic; its `Io.Println` is a
resolved builtin checked for admission, not a package link or a serialized
requirement. The original loose source and manifest were absent before the
archive ran from a new directory with its own home and cache. Only that run
emitted the 89-byte standard install banner (SHA-256
`B2DF93765C50879554226A76518D462D80FFDE925E0F3CB2BAEF2C0C9A4E6172`).
An independent source copy linked with `--no-plugins` to an AMD64 PE32+
self-linked image with no appended archive. The image was run directly from
a directory containing only the executable.

| Job | PID | At root exit / after drain |
| --- | ---: | --- |
| Run source | 57972 | 0 / 0 |
| Build ABI 2 archive | 106544 | 1 / 0 |
| Run cold archive | 96372 | 1 / 0 |
| Link Win64 image | 52448 | 0 / 0 |
| Run Win64 image | 20008 | 1 / 0 |
| `openspec validate execute-shared-integer-register-casts --strict` | 75632 | 0 / 0 |

All five healthy jobs and the single change-specific strict check were
enrolled before execution, exited 0, reached EOF on both streams and
naturally reached Active=0, with no forced cleanup. The canonical
foundation strict check, Cargo and unsupported fallbacks were not run by
this consumer gate.

| Evidence in `native-scalar-cast-consumer-af424038e6` | SHA-256 |
| --- | --- |
| `gate.ps1` | `152C4B1403E9B306F8A504F498B97EABADA0EE79E5DC594CA8D8BB44AE60A367` |
| `inputs.json` | `859B2F36F7830D2563AB83EE14AF725F6E2FF72C7337DE64D0242626AC3F2A80` |
| `receipt.json` | `4B2A5A6CAC3B65F4AE212F36FDA88BE5B8F909BC6E0F8D6B986CF363A66F214C` |
| `artifacts.json` | `8457E9EB02F2AD4F609889CBFF9BA47BA13EE068A18E3F0C0D164A35D585BE56` |
| `integer-cast-strict.job.json` | `C173E48D6EB1C2938175549FF47FF0E116E64AE037EB584982ADA27D1F527380` |
| `isolated.json` | `58DAC80EE08E5425D5A7CCB8AE60C9BA4F59464217CFD77F4D9881987CE8387D` |
| `app.wanglib` | `257070C12C89B45D544C2E887561527361D728C464525849696C4332273D6B83` |
| `shared-native-scalar-casts.exe` | `D18A7039372477EE4CF0A8B98D470F7A4C3AF93D4C627775C42D863A7782F6D0` |
| `wang.pack.json` | `4F011C864583FD13B18514CC4E7F874264AA1121C29BE453FF704F9CF75E1C38` |
