# Field metadata: focused Windows evidence

Foshan, Windows x64 MSVC, 2026-12-15. The field change is `8559bc9480954fa5360e7aefa084aaf86215181f`. The test and consumer checkouts have identical field implementation, tests and three input modules. They were **not** the same build.

## Checker and code generation

At `6102cde824ec3db9b4777ff67933612ca532e21b` (tree `09c019b651362e899c353a70f11973a888c61b51`), one `cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib --message-format=json-render-diagnostics -- field_target_ --test-threads=1` passed **4 core and 1 AOT**, zero failed, 128 and 91 filtered respectively.

- In both import orders, all four operations on bare and `type:` aliases reported `E_REFLECT_AMBIGUOUS_TYPE` at the quoted literal. This held for equal and different member layouts, before filtering by field, annotation or index.
- In-memory lookup separated both checked keys. A template, its generated instance and an imported value layout did not create a false conflict.
- A computed target retained both sources even with no answer rows. Pruning either source refused native compilation with `E_TRIM_REFLECTION`; pruning the builtin module also refused. The unit checkout lacked three ignored Windows objects, as warned. These tests did not link an image or execute a rejected program.

## Positive consumer

At `a4d9715a9382a9b9bf67ae76e751d25740a2fec8` (tree `b9e95a710d0aa4a60774e72d9bd6996ed2044133`), the only further merge was the independent cron change. One default `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics` produced the CLI. This checkout used all four existing Windows objects. The executable contained their exact bytes and the Types marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`. Neither a runtime rebuild nor a second unit run was needed. The CLI build retained three core and nine AOT warnings.

Stage `tests/fixtures/field-metadata.wang` as `probe/src/main.wang`, with the two sibling `reflect-distinct-classes/{left,right}.wang` files under `probe/src`. Use package `field-metadata`, version `0.1.0`, entry `src/main.wang`.

1. Run `wang run probe`, then `wang build-lib probe -o app.wanglib`. Match all three source names and SHA-256 values to the ABI 2 archive.
2. Rename the staged loose files and manifest away. Run `wang run app.wanglib` with a fresh home in a directory containing only the copied archive. The only stderr was `[wanglib] installed field-metadata v0.1.0 (3 module(s), entry src/main.wang)` plus LF.
3. From another fresh copy, run `wang build probe --no-plugins -o native`. Require `bin-aot`, three modules, no plugins, no appended archive and a self-linked AMD64 PE32+. Run `field-metadata.exe` alone in a clean directory.
4. `openspec validate reject-ambiguous-field-metadata --strict` passed.

Source, cold archive and PE each emitted the same **42 bytes**: `type:Summary\ncount\ncolumn\n+001\nUnknown\n42\n`. The first four lines are ordered, single argument effects. The unknown selector returned the empty string, the unique class kept its field and annotation, and the two qualified Cell values contributed 17 and 25. The consumer did **not** query an ambiguous alias at runtime. This does not prove the dynamic error exit by execution, stable serialized type keys, or other metadata families.

Each Cargo invocation had a 420 s deadline. Each of the six consumer/spec processes had its own 15 s deadline. All eight were enrolled before execution, exited 0, reached both EOFs and drained naturally to zero active processes. The archive, cold, PE and strict jobs sampled one active process immediately at root exit, then zero without termination.

## SHA-256 receipts

| Item | SHA-256 |
| --- | --- |
| Unit receipt | `5FC503660EF19B1BD236525DA69042AE6564645FDF27EE99665FBC36AE6794BC` |
| Core test / dependency list | `44011A5151B585E75B1BC246D251F378775A7C198189F8653D9850844ED4FFD2` / `C6FDD1310F7A54AB9A2A08228EE119684CCBC9465ECFFE0C80F2975F312A8ECE` |
| AOT test / dependency list | `A8A033F8E41444975D74B3C245EFC7EC5F776B0E1D6E6F9710944AC2AB678001` / `FFDF4778D2EAB2B5B6E5051E987CB834009BD2F4F2B2A515520F4C7B9950E637` |
| Build receipt / manifest | `33E0EE6C05A74818939E8F7059798E89645762A0D85683C3E2ED46A26FF8C4AE` / `01A7DC64B0E8BB88E1157273570CC62FFD00A4411A9540771B85E31DD0BE7602` |
| CLI / aggregate dependencies | `62F8434E2AEE22B619DD2418757DA08B3E5F15750E6D946E11685465D191E69C` / `84F3104FD173F4E06ADDF78DBF79701A7D96AD5B6F577AEE44975F50387FB111` |
| Main | `C174E7A3463F0E35959DDB8811026ED499E8915D9D0D341EF6A7CA57CA68153A` |
| Left / right | `D809F7131369F953F327DCE7EB38B7A0A17DDD30292422AD3144CF5EA0837237` / `7BBE3F868BB00875A026EDA4CA2C4CAA74D6C9FD7FC5ADB3513AEDC59C557342` |
| Consumer receipt / manifest | `6EEEFCA85AAEF53FF37EAEDAC9FA0A75D695D14B812AAD09B9A962A138550EF5` / `2805873CB41FE796303EFFEC6D8CD9BAD58F76F169C8A6EC59352616B242F654` |
| Archive / isolated staging evidence | `A569591D28E79778B5D4C4E19ACA4C45014BFBEE5D2A6DAB51FD587D714DA89E` / `0EB67198643A07480BA29979B41D2F4145A58D836C6C9D0C8FB720A388191D68` |
| PE / native pack manifest | `6202C66F158EAAD74B5E4FEA0E801277640F22F13AC406C1C73B11871F5B093A` / `C57453CA5141C1C4D76FA219E7763A6522299B4AF04A9CE6C6E2FC881C33A5AC` |
| Three matching stdout streams | `486CDCAC5E59A7C5F2F916046831636B58BE00B0FFA60B209DDBA8E6BB4B3721` |
