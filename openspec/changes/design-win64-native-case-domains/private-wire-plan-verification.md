# W3b.3 private receipt: declaration plan and in-memory wire

Foshan, Windows x64 MSVC, 2026-12-15 08:32 UTC+08. One invocation,
**5 passed, 0 failed, 0 ignored**. These are two independent Rust test
targets: the wire did not receive any output from a native producer.

| Input | Git identifier |
| --- | --- |
| Tested merge | `b8d914baaf474467a656d07d0675cacd62d4449d` |
| Tested tree | `02403b885286fe5142266f4749b74b6150ee0ef8` |
| First parent, declaration helper | `b408feaae65e703265f3c79b9da572dd399fe71a` |
| Second parent, CLI wire and earlier history | `8d66d54619e7eb0c445765453275c1fa2828f2c6` |
| Merge base | `5f5121385d26eddd5908eb84726c5495ac0daefa` |

The two parent deltas are disjoint: 168 paths on the modern side and
9 on the consumer side. Both raw diffs (all modes and blob IDs) matched
the corresponding delta to the merge. The [earlier ten tests and their
first configuration refusal](../own-win64-native-test-processes/private-case-receipt.md)
were not repeated. No result in that receipt is attributed to this tree.

## Observed scope

- AOT lib: 1 passed, 88 filtered. The [two-case input](../../../crates/wang-aot/tests/fixtures/receipt_pair.wang)
  checked as a single module. The complete selected order, distinct
  declared roots, input bytes and order hash matched. The private
  linked-case compiler stopped after the plan and declarations. No code
  emission, object linking, compiled table, native image or run identity
  was tested. [Build obligations](private-build-obligations.md) remain open.
- CLI binary test harness: 4 passed, 46 filtered. The [wire tests](../own-win64-native-test-processes/private-case-wire.md)
  compared the independent 224-byte vector, quiet and stop outcomes,
  version/entry/order expectations and partial observations. They used
  simulated Job facts. Neither the production CLI nor a control-stream
  writer, self-child adapter or Wang test executable was run.
- Separate outer Job: Cargo PID 68612 entered before execution, exit 0
  at 118895 ms, no execution or stream timeout (480 s budget). One member
  remained after grace. The private Job was stopped, root reaped and
  Active=0 at 120773 ms. This was **not** a natural whole-tree exit. No
  PID or identity is attributed to that remaining member. Outer cleanup
  is not evidence of a production receipt's independent three EOFs.

## Reproduction inputs

Fresh isolated target; dev/test debug info and incremental compilation
off. No `WANG_*`, in particular no `WANG_P01_TYPED_ASYNC` or
`WANG_AOT_CC`. Compiler wrapper, rustflags, runner, target and build-dir
overrides were absent. Both test targets received all five exact names.

```pwsh
cargo test --locked --offline -j2 -p wang-aot -p wang-cli --lib --bin wang -- --exact --test-threads=1 linker::receipt_manifest::win64_receipt_selection_matches_the_two_case_wire_fixture native_test::receipt::wire::tests::wire_v1_pins_ordered_selection_and_clean_file_bytes native_test::receipt::wire::tests::wire_v1_quiet_and_stop_outcomes_need_their_own_exit_and_job native_test::receipt::wire::tests::wire_v1_keeps_versions_entry_and_order_local native_test::receipt::wire::tests::wire_v1_partial_status_never_confirms_a_suffix_or_deadline

```

The private checkout contained **only** the tracked FS object. The
generated Rust asset table referred only to FS. Missing log, sync and
Types companions produced the expected partial-build warning. They
were checked at their canonical location, not copied, regenerated or
used for native linking. The six inputs in both source trees and the
canonical Types object agreed on
`wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`.

## SHA-256 evidence

Evidence set `w3b3-wire-plan-b8d914b`. Both actual test images were
identified by Cargo's Running lines and checked against their own .d
files. The snapshot also records the exact input file hashes, absent
overrides and separate asset roles.

```text
1B83D351B5D97D5CFC7F99BA7FC8EB67EE25D82E0F750882DF34E68281B6CE75  verified-inputs-and-results.json
38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB  cargo.exe
3D51BF5892C5476933F932DED8BCB9A0A12F5ADCC63646154EA7BCF334AA4D84  source-blobs.txt
CFB10B27DDA0C27CF7097EEC45A2119AFF1FD0982F4E1BF8A469CB9850CA43B9  snapshot.json
97086343A00A3F00BEC73371ABEDC488EBC8FC5CCA615C6A592274A8779B21B3  job.ps1
0E375C0D3A75BEC2146A642788C1E258D86C62B2703C2196FED429B165EF47A2  run.ps1
935F1C69AA91E88BEDBF50AA90E0F8B08089F20FDA0A5EE64749BA30B4BDFBBE  cargo.start.json
2C82B915DB9F5239A032A6E57866C12F3B2C0A242BB57612E4C43B8E4189203E  cargo.exit.json
930C74B6647E9B877F57FD90D3EC03E534FCB59E1AED07A436DCC7FE50F2F8A2  cargo.json
C30AABB0C58A84F1287F9E23485FE1E47031F68F0D060D1444570E0028A1C231  cargo.out
EE81F2AA2DF8041D721BA8A9D20B39AA80F23B43A36536A68C1A3787E6332CA4  cargo.err
DF976FC1BF603285A1D63109A365065EED64DA8CEE80FEC21762910D8227B370  target-opt/debug/build/wang-aot/2462f6cf72e82787/out/wang_aot-2462f6cf72e82787.exe
309721600A1F8BCADC3DBF5ABBA3CEEFFC9758801A903CCFEDA522F97E6A2934  target-opt/debug/build/wang-aot/2462f6cf72e82787/out/wang_aot-2462f6cf72e82787.d
20A24C695E07124ED8030ACAE216C1AF10917B684E5A577D5A08025877638932  target-opt/debug/build/wang-cli/a7401468ff35110a/out/wang-a7401468ff35110a.exe
56F5D9AB4E436128033B7CF26B0D92FA4A0E487A2B0F7C3A70DCC3F45D6B9C08  target-opt/debug/build/wang-cli/a7401468ff35110a/out/wang-a7401468ff35110a.d
DCA3E35A3C2DA2A159D59C69297483FC01145D409EB47969E8A0859F934F4A8E  target-opt/debug/build/wang-aot/9afb155957a26d0e/out/wang_aot_assets.rs
C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183  canonical/runtime-fs-x64-windows.obj
7BD81639D506A3248858C157DCD123AEC008EAF7AD11B70524D86E9D5093EE7D  canonical/runtime-types-x64-windows.obj
5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC  canonical/runtime-sync-x64-windows.obj
E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572  canonical/runtime-log-x64-windows.obj
69A981B6F5622D836FFDAAB87E5C0093A32BC4E2D78C77818793C1966CCF75B4  crates/wang-aot/src/linker/receipt_manifest.rs
B48E91068AED2A83315A4C1CE7FB285321AFB722EA43C3702F2AFAF2758FD651  crates/wang-aot/tests/fixtures/receipt_pair.wang
2F9E6E4268CA68B08C4A01BFAC5DD19F69DF95587A2D040FEF1C3797E096C193  crates/wang-cli/src/native_test/receipt/wire.rs
```
