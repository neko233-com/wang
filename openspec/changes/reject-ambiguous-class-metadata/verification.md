# Declaration metadata: Windows x64 evidence

Foshan, 2026-12-15. These were two distinct checkpoints, not a full regression run.

## Checked selectors

At `19f5f8f59a2cba058488455fb72ed66051be64a6` (tree `3428653dcfa0ad97acf9fa9472cc63cba0dc7f52`), one `cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib --message-format=json-render-diagnostics -- class_metadata_ --test-threads=1` passed **3 Core + 1 AOT**, with 132 and 92 other tests filtered out.

- For each of Kind, Annotations, Has and Get, both import orders and both short and `type:` spellings produced `E_REFLECT_AMBIGUOUS_TYPE` at the complete quoted literal. No ambiguity was resolved by the requested annotation.
- Exact checked class keys kept their own answers. Unprefixed ambiguity did not fall through to a function or global, while `fn:Cell` and `global:Cell` still selected their own metadata.
- For a computed selector with no answer rows, the projection still needed both class sources. AOT refused to prune either source or the reflect builtin. This was a compiler test, not an executable. The unit tree had the tracked FS object only, as indicated by the build warning.

## Three healthy paths

The frozen shared CLI came from `3008db7e25acab94f192fcfd983ea64743c317ae` (tree `6676b375ba270cb15ec6345311530368e96cc1d2`). Reflection code, tests and sample bytes matched the first checkpoint. The only difference in the shared checker file was separate definite-return analysis. The CLI and aggregate dependency file matched the shared build manifest. All four original Windows objects were embedded byte-for-byte, including Types with input marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`.

Stage `tests/fixtures/class-metadata.wang` as `probe/src/main.wang`, preserving the sibling directory `reflect-distinct-classes/{left,right}.wang` under `probe/src`. Use package `class-metadata`, version `0.1.0`, entry `src/main.wang`.

1. Run `wang run probe`, then `wang build-lib probe -o app.wanglib`. The WANGLIB/1 archive declared ABI 2 and contained exactly the three original names and source byte streams.
2. Rename all three staged files and the package manifest away. In a new directory with only the archive, run `wang run app.wanglib` with fresh home and temp directories. The only stderr was `[wanglib] installed class-metadata v0.1.0 (3 module(s), entry src/main.wang)` plus LF.
3. From an independent clean copy run `wang build probe --no-plugins -o native`. Verify the three-source bin-aot manifest, disabled plugins, zero appended bytes and AMD64 PE32+ header. Run `class-metadata.exe` alone in a separate directory.
4. `openspec validate reject-ambiguous-class-metadata --strict` passed.

Source, cold and PE each wrote **33 bytes**: `type:Report\nentity\n+001\nunits\n42\n`. The first three lines show single, ordered argument evaluation. The program checked repeated annotations, first-match lookup, explicit function and global selectors, and unknown defaults. The two qualified Cell instances contributed 17 and 25. No rejected program was run. The computed ambiguity error exit itself was not exercised at runtime; checked keys are not a persisted user identity. This does not certify generic metadata or same-namespace function/global collisions.

The unit Cargo job (420 s limit) and all six consumer/spec jobs (15 s each) were enrolled before execution, exited 0, reached both stream EOFs and drained naturally. At root exit the archive, cold, PE and strict jobs briefly reported one active process, then zero. No forced termination was required.

## SHA-256

| Evidence | Digest |
| --- | --- |
| Unit receipt / artifacts | `06E6D18F56257916486FAAB73F037EE4E3F65D9D777E84E65A4171D57A18B813` / `883CF7A32D64D9A8EFFC551BB0CA67ED007211FDC8C6018148E4BCC22146513F` |
| Core test / dependencies | `0525C19B6E60C136E12301A58303D8DF83BB5C2AE04717BF460AF3EDC7B2BCF3` / `5EE14749329A65F9B6FF54E68AE23A2462DE12B1A76C918BE5F3E66871F51A02` |
| AOT test / dependencies | `BC2AF2DF5A4D4BFAC4B55E8A5989406006721BA1709741D5CF6BDCC4FE6B1513` / `68A84EC2B7B9BF621931FF719F73E4CEC50B3CEA136FD3FE3CDEC0E869966847` |
| Shared build manifest | `52438666995891726C65227CE7E20B325A16D28E9A73C302E21213B14FC123DF` |
| CLI / aggregate dependencies | `53F29A37181ED9C9230629B0EE6D13D5435330BA4CB5F2A44081963FCF5AF69D` / `27613F1568F22F0CB25BD472891994B7078A1759590F401E67AC8497FA77FAAA` |
| Main | `7D0613C385F2388E10515505C51BC721EBF10D7CE67864FFA37E68A23294D764` |
| Left / right | `D809F7131369F953F327DCE7EB38B7A0A17DDD30292422AD3144CF5EA0837237` / `7BBE3F868BB00875A026EDA4CA2C4CAA74D6C9FD7FC5ADB3513AEDC59C557342` |
| Consumer receipt / artifacts | `D146D24A82CA1CA022CFDE2615CBC49085D824A7E4F95A46DDB8C44AAE31D5C4` / `B4BF1A40FBC636AB1A1EA6337A1DDBD2FB78E7C1DF70F1FA1C3C4DF7629ED6AC` |
| Archive / isolated staging evidence | `CEEB944083CDF4E7100300E8A1BA70EA5D2E163498125BF5DF8C36AF38A7B6D7` / `32885F0B889EF07E301AB69674416C146D398C1E487CA173809B4929710B06D1` |
| PE / pack manifest | `ECDD505E07404861C22F91A2AF01EB61524B9B842621D6418EAAF774CED37A46` / `DB0C70C4BBD616C63FA08C22C1666706E6CBC6D52CB1E8239BE09E087C4E3D48` |
| Three matching stdout streams / cold stderr | `710DFF1257F76514B6C575C0B32D9BDD713833607ED3C12421050336AA537790` / `2D67428BD7A451DE09FA58C77B4D5D914E24FD650384BA8482C5994B8CF5F1F1` |
