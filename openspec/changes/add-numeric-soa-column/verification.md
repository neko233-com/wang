# Numeric SoA columns: focused Windows x64 verification

Measured source `9dc484026f6d69e9b0846b696f25cf414550e81c`, tree `9d9af7d6b9219eeede25d0ecfa87b2a9e4439117`. This is the shared candidate containing the package from `ffab75a7778e41fde76d0c93d33c6b53cc0624e2` and a separate checker change. The scope here is one optional embedded package, not a generic array representation, a memory-allocation benchmark, or support on other targets. Catalog status remains **partial**.

## Inputs and build

The existing raw packages were unchanged. Physical source SHA-256:

```text
F8E9BE29FBC1E50E155AAD7A89D04A37E4DCA2EEAC742E242E64AB764CBEAC20  soa_float.wang
3330C170A721F844FE7CE3583724C93A28FBD9178178FA45B5424B82A61B082C  soa_float.test.wang
25E91EA9724A0733016C6BF52009A0D2D045D93A7E40077DB8076B0375F50272  soa.wang
95E51460B8E2AF036618CB29F3922ADB351DEA8F93AC4EB1E48EC4543A7C48DF  binary.wang
F62FEE6706BBCBFA20F1020D8CA9D792D15DE007AB4ED862F2582B9C4540EF59  builtin_packages.rs
8E10E92AB37FE740B7563C7CDAC01FB30EA431D97A87115E710B56235D9BC979  libraries/libraries.json
```

One offline debug-info-free target. Cargo JSON supplied the exact images and depfiles, rather than a guessed output directory. The checked library image ran **2 passed, 111 filtered**, both exact `builtin_packages::tests::` selectors: `builtins_are_named_and_non_empty` and `catalog_matches_sources_and_runnable_suites`. The [independent checker image](../check-immutable-query-aliases/verification.md) ran its five tests. Only then was the default CLI built once. No native assets were regenerated.

```text
cargo test -p wang-core --lib --test global_query_aliases --no-run --locked --offline -j2 --message-format=json-render-diagnostics
cargo build --locked --offline -j2 --message-format=json-render-diagnostics -p wang-cli --bin wang

E16ED01F84530A8B7D0F45DF7A7674DFFB0632B8B64C91E434D4EE51E281EA33  wang_core-2f0902cb067af24b.exe
01A16C00418E4600AE187539F823589DE44A469C7D616F0CF48B38596F84AF60  wang_core-2f0902cb067af24b.d
43A0748BFEB00AF2D1C7581918A12E5E1F14031358D66A307E2C96BD38617C67  wang_core.out
F860C398824F3B2197748D6B2CDF263CEAA73E262655D10B12DC6AB249770D13  wang.exe
F95B8ED2FB28237110B289DAD8DF671A21452A8464292A9B8B9EDE4AB02DCCE6  wang.d
BC73C0B570A4957F5F6EC83B09106F25FFE9EF817E1B4F995FDBCA011B9BBAC2  core.out
3F2D15C8FF8FD4654ECF49E0CD65D5AE72A5D444431F4B2B46B74CA7AFB97F56  core.err
AF32077AA161FCC4C923493002C3BD85DBDF1568E61B4073A6423E3462A89BE3  cli.out
3D65861BBA9A78F3D1EAA70CEFCE2452E8F7130821A08ECAB6BE61F833D0A3E4  cli.err
C1FDA52F5434839DEFAFD5AC1130E3FD676E222FDD55C6B6A5F99A579A0C1900  assets.json
0A49CB90CC56BB901C8871E24841C8F86FE267405CF664782F20C982AA2A9289  build index
C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183  FS COFF
3CDD48F8ACD63DA8756F7FEB45ED8D27710C3924903511C06C1395F583ED6A26  Types COFF
5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC  Sync COFF
E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572  Log COFF
```

The six ordered raw Types inputs agreed byte-for-byte and gave marker `wang_types_input_v1_f776151b8d120d7b9010cd288d1878ef53953a6e99dfd88ae8f92d699bbe76b4`, present in both object and CLI.

## Actual numeric paths

- `wang test soa_float.test.wang --strict -j 1`: 3 passed, 0 skipped, 0 failed. The existing byte alias observed `00 00 48 c1` at offset 4 after one ordered receiver/row/value evaluation. Both zero signs, the least subnormal and infinity survived. Reading raw `0xffc12345` did not overwrite it; writing its numeric value to another row produced `0x7fc00000`.
- Same file copied as `main.wang`: `wang run main.wang`, `wang build-lib main.wang -o program.wanglib`, `wang build main.wang --no-plugins -o native`. The entry was moved out of the build directory before cold load. Ran `wang run program.wanglib` in a fresh directory containing only the archive, and the standalone `main.exe` in another containing only the PE. All three executions exited 0 with **19 identical bytes**: `soa float32 passed` and LF. Only cold load wrote stderr: `[wanglib] installed main v0.1.0 (4 module(s), entry main.wang)`.
- Checked ABI 2, four source texts and four package links. `main.wang` imports `deps/pkg0/soa.wang` and `deps/pkg0/soa_float.wang`; the latter links to the same raw module, which links to `deps/pkg0/binary.wang`. The package manifest identifies a self-linked Windows x64 PE from COFF with plugins off. No alias-checker fixture was run.
- One isolated `wang format . --check` on the module, its suite, raw.wang and typed.wang: 4 files checked, 0 formatted.

```text
75BCE9E2F1E9E0CA3BB55746583722A8DCB999F3C94077AE3FE0064E11C005D3  program.wanglib
86873B53D99F887286A5FCB8FF6C5EB192ED7ACE2CF9AF43478F065F110DE413  main.exe
BBAE373C8113D236758BE99384184B29309327261A86935E0AB1C119A1E4C75A  wang.pack.json
4E1463F010569067A2DBC95FC93F9463F64F958A0772CB9E8D7E9EA53D18D99B  numeric-strict.out
3848717D799F62117D878732810FC0B25E3B5C64F536FC14F01C0075E250B655  numeric-source.out
FDD7F27FB00F26EE1CA42B905D8B6B87FD8202A6B601809009F4B332F1476699  numeric-archive.out
2DA19D632E23183EDA2AC208AFBA4B58AD6E5EA9FC1C33D46BC299EB7E4F4C4C  numeric-link.out
3848717D799F62117D878732810FC0B25E3B5C64F536FC14F01C0075E250B655  numeric-cold.out
2CDEFAC6CF3590E20DA47A7ACEBDE88AE8438BEF0487D0DB5541BF3C36DB1BB0  numeric-cold.err
3848717D799F62117D878732810FC0B25E3B5C64F536FC14F01C0075E250B655  numeric-pe.out
FBE7451A0897E26BE45CE8550654579533BFCBE328A4654B48C0FC0B76296BD3  numeric.archive-map.json
C5C92BB097B2C4F0EAB9B0507E99FDBE2367B3407765D97812EA8EB90CE7196C  format.out
```

## Policy: check only

Copied `tests/fixtures/soa-float-policy` into a separate directory with the template named `wang.toml`. The template was CRLF in the measured checkout. All responses used `wang-check/1`.

| Invocation after `wang check` | Actual |
|---|---|
| `raw.wang --profile raw --json` | Exit 0, 3 modules, no diagnostics with Math explicitly denied. |
| `typed.wang --json` | Exit 0, 4 modules, no diagnostics with Math permitted. |
| `typed.wang --profile raw --json` | Exit 1, two errors in the imported package, not the caller or its alias. |

Both errors were `E_MODULE_DENIED` in `<wang-stdlib>/soa_float.wang`, message “builtin module `Math` is disabled by the project module policy”: `Math.Float32FromBits` at 6:12, byte span [187,207), and `Math.Float32ToBits` at 11:26, [347,365). No denied program was executed. The open-profile archive's declared required list was `soa, soa_float, binary, Simd`; the above denial evidence is for source checking, **not** a separate restricted-host archive test.

```text
9D1A0ADBD908347508733E7EB0BB15CF9C2B2F4EC85D710EC28B9EE5B4E61B4A  raw.wang
781991A53832A49952FFA6341F9D13AE70A33B9E73063F3DE845D7D3FC1851B7  typed.wang
90C926D491942E92AF1A6F0CA01572C202CAAAADAA3C5F4E71CD247E595593CA  wang.toml.in
D09FEBA90D98ADC4D8AF68C4C7A8C92A040041D2D4EAEC6BF68A4AB46E7C7E72  raw-only.out
410EEE8BDD14A8FB3DF22D177CCD3F243ECEE50C0842C5C6B154A38A027D5F89  typed-enabled.out
A8D2A531736212C1A81E8C30CC666D825027AB5BF74DD1DACF99698F37AFD623  deny-math.out
C3A5B3E7DBD17D78C38FE888F06B6FB29118FA378988E014E0740E34351B4903  profile-diagnostics.txt
E427D40CD920C9E632F3E541C24B196AE8C05C4222BDD3FFCE6D3AB627E86114  add-numeric-soa-column.out
2C691C2CBA28E040F0E9037227D8C55829C2ACA46E2ADE3EECE55A46D9EE614A  soa.out
```

## Scope and receipt integrity

The two strict validations `openspec validate add-numeric-soa-column --strict` and `openspec validate soa --type spec --strict` succeeded on the measured source. This makes 12 SoA jobs, plus two separate query-alias specification checks. All 14 child jobs were enrolled before execution, reached both output EOFs, returned the intended status (13 zero, one intentional denial), and reached Active=0 naturally with no forced cleanup.

**Wrapper exit 1 after all checks**: while writing the combined index it also enumerated that open output, hitting a sharing violation. The 570-byte fragment was retained unchanged. A postprocessor checked the original PID/start pairs and terminal records, then wrote a separate read-only index outside the directory. It covers 14 × 6 original records and seven metadata files, excludes the fragment and itself, and relaunched nothing. No checks were repeated for this documentation.

```text
8C88CA66EA5952A7149FA13BA8CA51E9C5662C7ED427AC9421B5579AD8314E51  build harness
E3CBC7F2E7EF0E0D60D33F865D181742137D45747141ADF76771AF38CA773358  consumer harness
9CAE22EE66B6AADD9B35FC2990F6A619EC75633877F5B5656CBE821FC6918925  completed checks-summary.txt
AA4682AD0388778BD5B73BA4FD754AB2681C70E74FAA196A268CC99A80D526CE  incomplete index (not authority)
078A4871E9FCA1DA417BCD3BB8A2462484C609CEA13297CBFF8F8AF649D741CD  separate 91-entry index (7713 bytes)
```

No million-row benchmark, capacity/header accounting, general List layout or whole P0 completion is claimed.
