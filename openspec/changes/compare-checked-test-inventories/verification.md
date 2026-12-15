# W56: checked test discovery on Windows x64

On Foshan, 2026-12-15, **three runnable tests disappeared despite unchanged totals**. The [Wang tool](../../../tools/test-plan/README.md) identified each one and its reason. All 19 targeted invocations met the expectations set before running any of them, including six intentional nonzero exits.

## Inputs and selection

The tool and change files at `08afd16e5b0d4019b82211ab4b4094c1a1e00a42` matched combined commit `726e72a261d8f1a4e4b4f3837ca3547e721f7695` (tree `460b099f56e35bf19a9a3b2baf560fb7e470a4f2`). The frozen CLI and dependency file matched before and after the gate. Paths below are relative to `tools/test-plan` for Wang inputs.

| Input | SHA-256 |
|---|---|
| wang.exe | `289AE73DADC9B13207D252268D1C56C2F101A9BC1259496882249D61778E45B5` |
| wang.d | `DE2FB44B9B9DA3208DC1FF8D61ACFE3C4FEF914CA7F2F07A1BCB356E019995CE` |
| wang.toml | `A0D43638BA87277D340EEE4F81CF0D05BB8742A781EDEC3F368D678EE8091E80` |
| src/main.wang | `9FD7F731C8EC7536DDBFD19B67463AAAC0E6F7F6AA4E55157516719DA51973CB` |
| src/inventory.wang | `B1FD82AB58A0BFE1BBD1841413BBC68D3EAEF86353841561568B36C5F6FBDDA3` |
| tests/inventory.test.wang | `A4F354D24ECCA8441A66CD5AB74CCEB8D18429DDB87974C59D84C7CA89BC3DC5` |
| examples/before/suite.wang | `532B104347A316FECB9D32E8EF9D5D2A6721684528CCCA85FA2DAB87AC704810` |
| examples/after/suite.wang | `C63113E612601F354A36820241F8CFD4E8B6FEBACCB49561C3875AA9DF0A6982` |

Only `tools/test-plan/tests/inventory.test.wang` ran as a test suite. In separate fresh directories, `wang test <file> --strict -j 1` passed **7/7** with no skips; `wang test <file> --native --strict --native-timeout-ms 10000 -j 1` passed **7/7** with zero unsupported. `openspec validate compare-checked-test-inventories --strict` passed on the measured source.

## Independent discovery oracle

`wang test tools/test-plan/examples/<side>/suite.wang --list --json` **listed**, but did not run, the example cases. Each manifest matched its independently specified rows, labels, reasons and counts: host `windows`, file/group `suite.wang`, one file, five test rows (four runnable, one skipped) and one excluded row. Only `kept` remained runnable across both.

| Side | Runnable, in order | Skipped | Excluded: test functions must take no parameters |
|---|---|---|---|
| before | changed, disabled, kept, removed | restored | fixed |
| after | added, fixed, kept, restored | disabled | changed |

The lost keys were `changed` (excluded), `disabled` (skip), `removed` (missing). The gained keys were `added` (previously missing), `fixed` (previously excluded), `restored` (previously skipped). The program reported both directions, not a net count.

The third real list used the filter `not_present_w56_xyz` on the after file: one selected file, no test rows and no exclusions. Seven source-VM commands used `wang run tools/test-plan --` plus the following arguments:

| Arguments | Exit | Expected and observed |
|---|---:|---|
| `after.json` | 0 | discovered, no baseline |
| `--baseline after.json after.json` | 0 | discovered, no gains or losses |
| `--baseline before.json after.json` | 3 | loss, three lost and three gained |
| `empty.json` | 3 | empty, disallowed |
| `--allow-empty empty.json` | 0 | empty, allowed |
| `--baseline foreign.json after.json` | 2 | stderr: `wang-test-plan: different discovery hosts` |
| `counts.json` | 2 | stderr: `wang-test-plan: current: contradictory discovery counts` |

The two invalid-input controls used a synthetic Linux host on an empty baseline and a total of six for five current test rows. They wrote no stdout. Exit 3 is a valid policy report, not a runner error.

## Source-absent consumers

`wang build-lib tools/test-plan -o app.wanglib` produced a server ABI 2 archive. All five module sources matched the exact input bytes for main, inventory, flags, fs and os. `wang build tools/test-plan --no-plugins -o native` produced an AMD64 PE32+ image; the pack identified `bin-aot`, x86_64-pc-windows-msvc, no plugins, PE runtime sections and zero appended bytes.

After both builds, the two staged Wang build inputs were renamed out of the source paths. Each consumer directory started with only the copied artifact and the two JSON files. Each command had a fresh home and temp directory. `wang run app.wanglib --` and the self-linked `wang-test-plan.exe` ran the same two baseline comparisons as the source VM. Each of the three paths independently matched the complete expected compact JSON bytes and exit codes. Only cold stderr contained `[wanglib] installed wang-test-plan v0.1.0 (5 module(s), entry src/main.wang)` followed by LF.

| Evidence | SHA-256 |
|---|---|
| before, 791 B | `F122067CFE9C9AB7892D84D49E025AFE9F0FE48E813779B7F58F6FE7BAFDDBE1` |
| after, 789 B | `1B7F90EA36F8B295975DE59BA6D21BB191149EC11F718D839B11B93B742FB9EF` |
| filtered empty, 140 B | `D8129F86BDC073E9CDC4D30704F31F6472B588FFB502E4C3CD9B533899F199A5` |
| same stdout, exit 0, 271 B | `EA08B637DB9B338AC8873FF0D00BEE80B55555F7B3C91E08007D8AD0C8D277F7` |
| loss stdout, exit 3, 486 B | `BAC93A4A111EA904F214B267540E02F95BF2AE724EDA4A99A32E2F6E28824547` |
| app.wanglib | `D0BD5E76C15C1C51DCEAA7120D15A797BF723D68C430EBA386AE8A0F2BA24EDF` |
| native/wang-test-plan.exe | `D06B808FCBF742E1FF1D7147011AC853564456BE64BCE3C02B3803392C486D73` |
| native/wang.pack.json | `0DB575428A3703CF1223173FE340D046F75FC423FF94DBD858B50ACAAF23FE6C` |
| gate script | `0C1818EBF4E2E95B7014B7E4AC140411BE8BAF3C1EDF73BD909E6ABBB76C366C` |
| pre-run oracle | `7723D48A28459DBAF8AFF0C6FE41D8D30D12A2870647DC4B095BC6E41A2A66CD` |
| local receipt.json | `4D3F2F8419DA7048BBAB4A8A35FC49B3E9241D7B67CABBE79C3213D723A1F0B2` |

## Process accounting and limits

Each root joined its own Windows Job before execution. All 19 roots were reaped with both output streams at EOF. At root exit five Jobs already had zero members and fourteen still reported one; all reached zero naturally before cleanup. No forced termination or retry. Exit distribution: 13 × 0, 2 × 2, 4 × 3.

| Group | Root PIDs in order | Per-command budget |
|---|---|---|
| VM and native unit file | 18576, 112744 | 30 s |
| before, after, empty | 27048, 30096, 53464 | 15 s |
| source arguments in table order | 49996, 101156, 89412, 21960, 66436, 15088, 50296 | 15 s |
| archive and link | 86956, 116192 | 25 s, 30 s |
| cold same/loss, PE same/loss | 123552, 69804, 15976, 50124 | 15 s |
| strict change | 39300 | 25 s |

The caller must keep the selection comparable: the manifests do not certify the source revision, profile or filter. A discovery report is not a passed test run, native eligibility or private runtime admission. This receipt covers the named Windows checks only.
