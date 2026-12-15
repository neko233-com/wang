# Local strong-member records: Windows verification

Scope: an ordinary private value with a `uint32` tag followed by one `Arc<int64>` and a checked local lifetime. The [core receipt](core-verification.md) records the initial accidental export, its fixture-only correction and the six passing checker/VM cases. The two checks below are separate; neither repeats those tests.

## Failure paths: generated control flow

Commit `4c03c59d3539b3f0a1c83a3a096cbd4d4e8ae3bd`, tree `df5e8fceb38a75e36b337f6a034551eef0369f6d`. One locked offline job, two build threads, debug info disabled:

```
cargo test --locked --offline -j2 --message-format=json-render-diagnostics -p wang-aot --lib -- native_case_tests::owned_record_failure_releases_current_locals_only --exact --test-threads=1
```

1 passed, 75 filtered. The test lowers a real test-mode function and follows the retained/released SSA operands to the two allocations. It does not run a failing application. Before initial acquisition, the failure edge has no owner to release. Before replacement succeeds, the two live bindings both refer to the first allocation. Successful replacement drops the old member, then the assertion failure and normal continuation both drop the saved first and current second members, in order. The shared failure exit does not release them a second time.

This tree had only the tracked Windows FS object. The build warned about the three absent companions; this check is evidence for generated Cranelift IR, not native linking. The Job exited 0 in 115776 ms with both streams at EOF and zero active processes without forced cleanup. Binary and dependency list were saved separately before the target was reused.

| AOT test material | SHA-256 |
| --- | --- |
| Test executable | `1DCADFA4C77E9D988DA23A986EBB7BBB689D6C71A795879EBCACE938B77361B7` |
| Dependency list | `62FF276F3A211318C24069B0F2E6D0886C0397ADC9877B9AA23DE4CCF4F6C170` |
| Raw stdout | `75E0D0BA53FC932FE75992C3ED52D52F49F5C2487DC93A6B4AA815B74B0F4CCB` |
| Raw stderr | `EAFDE6D4D58BFD2FDB2725A7061DCA4D5B940E95A2026896F6419577B221265A` |

## Shared CLI and self-linked Win64

Commit `5c162e9fde934f6682eb58425839f3764909c5c9`, tree `416af2628d4bde1ffb23a2b85d9cf4f988e2a33e`. The O1 fixtures, transfer and projection modules, VM and AOT ownership modules, and native test file were compared with the scoped AOT revision. The combined tree also includes newer storage and scalar checks. The frozen CLI and dependency file matched the actual build outputs. All four runtime objects were present, and both the Types object and CLI contained the unique marker recomputed from the ordered six raw inputs:

```
wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98
```

Exactly 11 bounded jobs passed. Each child was enrolled before execution, used an isolated Wang home with no inherited Wang override, closed both streams and reached zero active processes naturally. Only the diagnostic check exited 1, as expected. No second CLI build, duplicate native suite or full regression was run by this gate.

| Check | Observed |
| --- | --- |
| 1. `check main.wang --json` | LF-normalized `extract.wang.txt`; one `E_OWNED_RECORD` on `x.owner`, bytes 148..155, line 8 column 19. Not executed. |
| 2. `test owned-local-arc-records.test.wang --strict -j 1` | 1 passed, no skips or failures. |
| 3. `layout main.wang --json` | `m0::ticket`, size 16, align 8. `serial:uint32` offset 0, size/align 4; `payload:arc<int64>` offset 8, size/align 8. |
| 4. `run main.wang` | Exact expected output. |
| 5. `build-lib main.wang -o program.wanglib` | WANGLIB v1, ABI 2, one entry module with the exact input text. |
| 6. `build main.wang --no-plugins -o native` | `bin-aot`, x86_64-pc-windows-msvc, COFF, PE32+, retained PE runtime, no plugins. |
| 7. `run program.wanglib` | Archive alone in a fresh directory, original main moved aside. Exact expected output. |
| 8. `main.exe` | Only the copied, hash-verified executable in its working directory. Exact expected output. |
| 9. `format … --check` | 1 file checked, 0 formatted. |
| 10–11. Offline OpenSpec `--strict` | Change `own-local-arc-records` and specification `ownership-memory` both valid. |

The [same positive fixture](../../../tests/owned-local-arc-records.test.wang) was used byte for byte as the entry source. Its assertions cover both branches, retaining the previous value, overwrite and self-copy, live and expired weak observers, an existing lexical strong owner, and cleanup at early return, continue, break and block exit. Source VM, cold VM and standalone PE each produced exactly `owned record passed` followed by one LF (20 bytes). Only the cold run had stderr: `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)` followed by a line ending.

The logical layout fingerprint was `sha256:48c04cdc073aeec636b8976ee9d2b3a46f146443e59d0036ccede1a69cc232d9`, checked independently of CLI reporting. It gives no permission to serialize a handle, borrow its address or place an owner in POD storage. No arbitrary reference aggregates, user destructors, task transfers, FFI layout or cleanup after a fatal process trap are claimed.

| Shared verification material | SHA-256 |
| --- | --- |
| Wang CLI | `D3D28D6A99ED8288B10308DE23DDA1E0BD3732B44352D492E728DB387DB62E63` |
| CLI dependency list | `BCD990AF204259A70B2A79A6852918E2AC98B14029BB4D160E934538D1DE6918` |
| Runtime FS | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| Runtime Types | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Runtime Sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| Runtime Log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| Positive fixture | `9F77758D83BA596C5C269CF164D0A074F3493407690487E4C9D4D8EE3DF108CA` |
| Negative fixture (LF) | `7215BDAE6B5D8BA25B29DA6C9E261EC81C6D55ADD454D1C8E2D06AFF29E2354C` |
| Negative JSON | `2B30E6255074903550F352E6A844A7F94BF0B36C5139D7B1F66EC445412425F3` |
| Layout JSON | `A6442C3532C6547818088D7805826FE7D6A3ED806BF6AF8C4F7DA5B792DB56DD` |
| ABI 2 archive | `6FEECCB7734819EBB34916057C1B75C53BAD246448A2793C4BA06B35AA9D18DB` |
| Native image | `0FBCAA9DDDEF24E9C8AFD3671656C9EA9B148B0CD56BB529BB8BBA8E64EBF2CA` |
| Pack manifest | `FA3D188BD744561153BD147CF84D054F34FC2F5BD3881C8D6A605D93F0049AF9` |
| Each successful program stdout | `736438650CE73E2DEB82ADFB9B2A3AE9FC1C75E2C41C9C555B3B171039859934` |
| Cold stderr | `E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825` |
