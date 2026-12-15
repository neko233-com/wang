# Signed integer recovery from any: focused Windows evidence

Windows x64 on Foshan, 2026-12-15. Tested commit `28e028bfd2408e831dce4b630e5503521ce0c334`, tree `d91ad57751804851c21ee6fda0a7a22ec5ab249c`. The signed-literal change `a15e6d0aa8e289b5192e3641d49299f00d6b3346` is an ancestor. The AOT sources, regression fixture and change spec are byte-identical to that candidate. All hashes below are SHA-256.

## Compiler proof, not rejected-program execution

`cargo test --locked --offline -j2 -p wang-aot --lib --message-format=json-render-diagnostics -- native_any_signed_ --test-threads=1` passed 3/3 on the first attempt (93 filtered out).

- `native_any_signed_literals_aliases_and_typed_wrap` compiled the fixture in memory.
- `native_any_signed_written_width_precedes_widening` required `E_NATIVE_ANY_INT: cannot cast` for 128 and −129 targeting int8, 32768 targeting int16, and 2147483648 targeting int32, each in a wider int64 result context.
- `native_any_signed_unknown_or_reassigned_has_no_origin` required that same diagnostic for a parameter, a returned value, a reassignment, a join and a computed expression. No rejected input was run.

The library phase had the tracked FS object only, so Cargo reported three missing optional local objects. No linking evidence is inferred from this phase. Existing warnings included the separate unreachable float and bool arms, not a new numeric tag or coverage of those types.

## One shared CLI, one healthy fixture

Only the three missing ignored assets were staged in the isolated worktree before `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`. Six raw Types inputs reproduced `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`. The CLI contained the complete FS, Types, Sync and Log objects as well as the checked MINSTD source. The aggregate dependency file and individual compiler-unit dependency files were frozen separately.

The fixture `tests/fixtures/native-any-signed.wang` was copied verbatim to `probe/src/main.wang` in a local package named `native-any-signed`, version 0.1.0. The fixed expected stdout for all three executions was exactly 51 bytes, with a final LF:

```text
42
-128
127
32767
2147483647
9223372036854775807
1
```

This includes the direct alias through `any`, a negative int8 lower bound recovered before widening, four positive signed limits, and a separate ordinary typed `257 as int8` result of 1. It does not imply erased values are allowed to wrap.

1. `wang run probe` matched the oracle; stderr empty.
2. `wang build-lib probe -o app.wanglib` produced WANGLIB format 1, ABI 2. Its sole module was `src/main.wang`, byte-identical to the fixture.
3. Both loose source and manifest were renamed out of the input paths. In a fresh directory initially containing only that archive, with isolated home and temp directories, `wang run app.wanglib` matched the oracle. Its only stderr was `[wanglib] installed native-any-signed v0.1.0 (1 module(s), entry src/main.wang)` plus LF.
4. An independent byte-identical copy was created only after cold execution. `wang build probe --no-plugins -o native` produced one AMD64 PE32+ image. The pack reported `bin-aot`, `x86_64-pc-windows-msvc`, plugins off and zero appended bytes.
5. `native-any-signed.exe` ran directly from a directory with no other files, matching the oracle with empty stderr.
6. The installed offline `openspec validate guard-native-any-signed-integer --strict` reported the change valid. The unchanged canonical spec was not retested.

## Process and artifact ledger

Every root was enrolled in its own Windows Job before execution, with separate redirected streams. Both Cargo invocations had 420 s limits; the six consumer jobs had 15 s each. Every root returned 0, both streams reached EOF, and every Job reached zero active processes without forced cleanup. Cargo PIDs 27844 and 89996 saw 0 and 1 other heavy roots respectively. Consumer PIDs in the order above: 42120, 29168, 15680, 56184, 5648, 99220. The archive build, cold run and PE briefly reported one active process at root exit before natural drain.

| Artifact | SHA-256 |
| --- | --- |
| AOT test binary | `0428BB6C51C3BFE19943B9CDA1CAFF0E067A579BEA3BD2220DE24BDD74007738` |
| AOT test dependency file | `BA5FEFCFF5102E7E3D60FC6BA2116B2CD3491BDBBA22F863AAE24F43BE0066F3` |
| Shared CLI | `C8088DE3BB6100E8D818EEFAE50C111E127432BDDF0A281352ED35604108EA47` |
| Aggregate wang.d | `0C8A38EB6AAC940CE9F1830BB48A249E6744F59FA7CB9921EE0FF3DB5523E112` |
| Fixture | `36895B2CE9F1CB7B524F899CA9D9CAB0480EFA0F18034B018541D5EE2C71D846` |
| Package manifest | `7A8BF0959281A061F6DD251C4793DA7BDCD287B162DBF9FD0EDEC4D5F04323DB` |
| Archive | `25C718537276233B7C9FAD5FB8B9AAD9936709098BB07662F8851C24E696B296` |
| Cold-input isolation record | `E5647EB09EDAA140C8117A88127B9CA89FCAEE5025E9B80B58203C023E3633AE` |
| Native image | `F12EAE6D38128CEE79C478BB9BE876EF0A21EE151C825DFE2C187264CD1F9EF3` |
| wang.pack.json | `C8725F10220F8ADF77DD220121EFB8F5EBC8D7D8740DF49565BD136807EA9D98` |
| Each stdout | `E920F0C51ECB8B71F4E2C997C993DD1C0C218190B31E5B08EA1390286F2ACC09` |
| Cold stderr | `6314046E43F85AF6424CAC3F9F667940492456671EE76249B8913B750DA59677` |

| Local evidence bank | receipt.json | artifacts.json |
| --- | --- | --- |
| signed-any-28e028bfd2 | `703CA3F731EDE399F55597CDA075B30FBF76AA6804C4FA5EA63B445847C7F3C8` | `C72D10DE72BCA345A1B44E084C00A203199254680BAFF26515A97A3270DFB70B` |
| shared-signed-28e028bfd2 | `972D52E536552F70610405BCA63C4AAEC0B4450F9C966AB13CBF81EB7FEEFD0B` | `42160AC844EF95BC1D513076F0999D606624C1EDE43080F50E2F9B217617328E` |
| signed-any-consumer-28e028bfd2 | `2B3741659F7B8D3DDEC2272904AA20319FDF24846412A33197705ECB076AAE55` | `4706C6BCFC114F606D09DF72D9D85A1AE7626A3CF31E97C5BDCD9B36320E8A7B` |

These observations are confined to the checked local signed-literal subset on Windows x64. No general native dynamic recovery, unknown/indirect value acceptance, other-platform parity, ABI change or broad type-system completion is claimed.
