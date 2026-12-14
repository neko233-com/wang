# Windows x64 types refresh: integrated evidence

Foshan source `1d1b21211a468ea7c1792bae3a59ece787d03327` on `51f85ffe565a89118e77bace1fb486f8ce8a428a`. All hashes below are SHA-256. The six input files were read as bytes in manifest order, on this checkout; a differently configured checkout may use different line endings.

- The mutually exclusive `-Force -TypesOnly` invocation and an occupied, privately reserved stage both exited 1 before compiling. The latter preserved the reservation. All four prior object hashes stayed unchanged.
- One `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly` invocation compiled only the types object. Its single external marker function was `wang_types_input_v1_e7904bd3d335de8828b69458e06222722ed48358e2461b8d19eecf054a53259f`. Independent byte serialization produced the same digest twice; the actual Rust build accepted the definition. The other three object hashes matched the input set and no new object was tracked.
- Isolated, build-script-only checks used copies of the inputs, not the compiler checkout. Changing `ownership_runtime.inc` alone, converting the sole input marker definition into a COFF reference, and substituting the previous hex-compatible but unmarked types object each exited 101 with a `-TypesOnly` hint before emitting the table. Omitting types emitted the explicit partial-build warning and no types entry. No stale object was linked or executed.
- The [Arena PE](../release-ended-vm-arena-storage/verification.md) had no export directory and no marker-name prefix in its image. The marker is source identity, not a signature or proof of compiler flags, toolchain version, unrelated runtime objects, concurrent writers or arbitrary cached results.

## Build and partial validation

```powershell
cargo test --locked --offline -j 2 -p wang-cli --test windows_process_text -p wang-aot --test asset_manifest -p wang-core --test checked_arena_lifetimes -- --nocapture
cargo test --locked --offline -j 2 -p wang-core --lib -- --exact value::ownership_tests::arena_one_hundred_thousand_allocations_bulk_release --nocapture
```

Default features; experimental switches and compiler override unset; dev and test debug levels zero. There was no additional CLI build. The first command passed 6 asset tests (including every raw input and local include coverage), 1 [process-text case](../fix-win64-process-text-ingress/verification.md) and 7 checker/lifetime cases, with no ignores. The second ran exactly 1 VM capacity test. The real CLI used by the first test target was located from the `CARGO_BIN_EXE_wang` dependency record.

| Artifact | SHA-256 |
|---|---|
| CLI | `B35B1BCC4665FB064A5E5C694F652DD299AB790746FDDC7B2834BF11D796CDB5` |
| Process-text dependency record | `ED4AA2E16E3D1A35EB759903CC9C11F8719A28733BC6A05510290BD78D61421E` |
| Build script | `A30E360EE94473D251CB4CA6C16A0853A3CC5C37679130A617BBB7CDB933EECD` |
| Generated asset table | `F2CCFF9EC2E9AC1B83A131BC91E5454E1C52B352C06E7E2AF329C800D4623F01` |
| FS | `F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6` |
| types | `B219CAD49BAA2316DBAEC6DAEAF27DFF235F429ABB356BBD3565474711723CC5` |
| sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

There were 19 integration Jobs: two early script refusals, one types refresh, two Cargo invocations, four isolated build-script checks, seven commands on the Arena entry and three small VM smokes. Each was suspended before entry, deadline-bounded, waited and closed at zero active processes. Seven OpenSpec checks were separate. No general full-script failure injection, whole suite, other platform, hosted override or release gate was run.
