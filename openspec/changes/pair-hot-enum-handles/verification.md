# Windows checked enum handle receipt

Source `1d3df292e911bd6b40639e4884132f49b83a2cd5`, tree
`7f1c899aac5cebd4fc253b7898efbf11156b2faf`, based on
`7db67abc6e87b115dab188723e0d5673cd8a2840`. Windows x64; isolated target,
locked and offline dependencies, dev/test debug 0, no Wang opt-ins.

## Focused tests

`cargo test --locked --offline -j 2 -p wang-core --lib hot_schema::handle::tests:: --message-format=json-render-diagnostics -- --test-threads=1`

One invocation: 4 passed, 0 failed, 0 ignored, 114 filtered out. The
compiler also reported three unrelated unused-code warnings in reflection.rs.

- `hot_schema::handle::tests::reordered_owner_retains_allocations_and_live_and_expired_observers`:
  loaded two checked graphs in one VM. Reversing imports changed all five
  graph-local slot types while the paired module and the full mapping
  (Idle = 3, Ready = 7) stayed the same. The new declarations reversed
  member order and initialized to Idle. The retained Rc and Arc still
  printed `7\n7\n` through BufferHost, with run status 0 and one reload.
  Weak pointer equality confirmed the same owners, both live observers
  and the same expired observer; strong counts were 1, 1 and 0.
- `hot_schema::handle::tests::checked_owner_matters_even_when_keys_and_all_codes_match`:
  the other module using identical local keys and codes was incompatible.
- `hot_schema::handle::tests::every_checked_member_must_keep_its_name_and_code`:
  changing an unused member, renaming, removing, adding or swapping codes
  failed the comparison.
- `hot_schema::handle::tests::owner_kinds_stay_distinct_for_the_same_checked_enum`:
  Rc, Arc and Weak each matched only their own kind across reordered keys.

Only the first test loaded values in a VM. The other three used valid
checked graphs and the schema comparison, not live migrations of
incompatible values. This evidence covers direct ordinary enum arguments,
not class remapping, payload enums, arbitrary rollback, archives, watchers,
native Wang code or other platforms.

## Specification checks and process ownership

- `openspec validate pair-hot-enum-handles --strict`: valid.
- `openspec validate hot-reload-modules --type spec --strict`: valid.

The local Node OpenSpec checks had empty stderr. Each process was enrolled
in a separate Windows Job before execution. Cargo (PID 70968, 300 s limit)
and the change check (14452, 20 s) reported zero active members at root
exit. The canonical spec check (40248, 20 s) reported one unidentified
member at that instant, then drained naturally. All three exited 0 with
both streams at EOF, final Active 0 and no forced stop.

## SHA-256

The PE below is the Rust unit test harness. Its depfile lists interp.rs,
hot_schema/handle.rs and hot_schema/handle/tests.rs.

| Evidence | Digest |
| --- | --- |
| Inputs index | `03BB3266C379A1F9559B73672196CD052B7C7450C20BA8E6545C84C1EC282238` |
| Compiler artifact JSON | `40EFC3C8406EAEA6F4565565C20B2E6E3AC521D50AC10B1B3E8D6263F2AE6842` |
| Artifact and cases index | `F58560457318B7DD1BC9EE2AAD4AC4A94319086A7EB5F1B0E2C0793BE128E1C0` |
| Rust unit test PE | `2429C80C27F0EC7053DF4A1EAA4964C9104E406D54825EFB32BCDFBA515B475D` |
| Rust unit test depfile | `9FF726481E6900F26C4F79A454C65CC7DB3512B615E6A674EC76D2DCD8559380` |
| Cargo stdout | `DE0857A2D2A41CE15D7BD45C35A0E68D6073DE6E66F93A0C3546BA8D8DAC1BCA` |
| Cargo stderr | `585020A308A6B51A9F3FDFE9686E1272471E5A4B82178167239E196C2F01129C` |
| Cargo Job | `821563D5287F0EAF2C8D30AFA12BDB8CB4B3AD1E380B685929E2AD84C8D85789` |
| Change stdout | `2E4192A2513AF5259280DC90122D714EAEDB6F519A46F51ED43C8EDB834F1369` |
| Change Job | `AF33E96FC614ED778AD2F12B411FB023368495898325C41FF8D2BE7482E9ACA5` |
| Canonical stdout | `F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB` |
| Canonical Job | `CFEBDC8DCD0EC0BDEF91B94F438A50B00E77F6D253A67A4C02871808AD12246B` |
