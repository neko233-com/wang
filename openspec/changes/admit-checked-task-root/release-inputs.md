## Release contract, not a measurement

No approved ENTRY_V1 object, input receipt or new Windows run accompanies this source change. The independent release builder must issue the receipt before the checked feature can be used. A user project cannot supply it. Never run a previously built application as evidence for a new compiler.

### Trusted write side

1. Pin the candidate git tree, raw checked-out files, CRLF/LF policy and exact x64 MSVC compiler/assembler paths, file IDs, versions and executable digests. Lock a fresh private output directory on a local volume; reject reparse points, aliasing, preexisting outputs, alternate tools or include injection. Record and verify at both ends the absolute paths, final resolved paths and file identities; clear CL, _CL_, accidental compile options and test selectors. Use the approved same-toolset includes. No implicit compiler search or checkout-supplied application runs as a preparatory step.
2. For the checked ENTRY only, frame the UTF-8 prefix `wang_fs_root_input_v1_`, the exact flags below (through the final equals sign), then each relative UTF-8 name and its raw bytes in `linker/coff/checked_fs/assets.rs::ENTRY_INPUTS` order. Each field has a little-endian u64 byte-length prefix. The marker name is the prefix plus the lowercase SHA-256. Check the complete 18 inputs and the compiler's actual include closure. Do not normalize source bytes.
3. Invoke the authenticated compiler directly with the flags, marker, a fresh /Fo path and this checkout's runtime.c. No other runtime, case, object-only, test or observation macro is permitted. Assemble a separate stack contribution from `src/chkstk.asm` with `ml64 /nologo /c /Fo<fresh-stack.obj> <source>` or attest an existing exact same-source/tool/flags assembly. Do **not** merge a second stack hook into ENTRY. Ordinary merged FS is not an input.
4. Before approving a digest, independently inspect the new actual AMD64 COFF definitions, section flags, relocations and undefined providers. Confirm one exact ENTRY marker, mainCRTStartup, the seven actual checked hooks and an unresolved generated main/image. No instrumentation or ordinary scheduling substitutes. Check the stack labels, Types six-input marker and canonical Sync/Log ownership against their own previously reviewed provenance. No invented Sync or Log source markers.
5. Separately approve a read-only build receipt for those exact artifacts and raw assembler input. The approving step pins both receipt contents and its digest before provisioning a clean compiler tree. The consumer must compare the pre-approved receipt and the copies against the issuing evidence, not compute an allow-list from files found in its own assets directory. A substituted source checkout or release authority is outside the trust model; the text file is not a digital signature.

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=
```

Raw source projection at the source pin, **not object hashes**:

- ENTRY: `wang_fs_root_input_v1_a1721b29a9de3cf9a168ed7ed68afcc73353cf3e82a896463685280d193d45b5`.
- Types: `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7` (existing raw six names from `build_support/windows_types.inputs`; no ENTRY prefix or flags in this digest).
- Stack source: `C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60`.

### Compiler read side

Under `crates/wang-aot`, `build_support/checked_root_v1.sha256` is six lines of `ROLE SPACE 64_HEX_DIGITS`, in this exact order. LF or CRLF, optional last newline, no BOM, whitespace padding, blank lines, comments, zero digests, repeated hashes or filenames. Hash the raw bytes. The receipt's names are roles, never arbitrary paths.

| Role | Fixed file |
|---|---|
| entry-fs | assets/checked-root-v1/entry.obj |
| chkstk | assets/checked-root-v1/stack.obj |
| types | assets/runtime-types-x64-windows.obj |
| sync | assets/runtime-sync-x64-windows.obj |
| log | assets/runtime-log-x64-windows.obj |
| chkstk.asm | src/chkstk.asm |

Only reviewed pins can be compiled in. The build script checks each file against the independent parsed value. At use, the linker checks the embedded bytes again against those same approved values, including the assembler source. The two dedicated objects do not participate in ordinary first-prefix discovery. An absent, partial or mismatched selected set is not permission to change the ordinary FS. The ordinary SDK retains its own preexisting validation. Never read a release manifest, SDK object, program object or cache record from a project at invocation time.

### One proposed Windows gate, not run

- Record the exact source, tool and assembled-input identity before, during and after the build. Use pinned executable paths, bounded pre-enrolled Windows Jobs, isolated working directories, both stream EOFs, exit and final active count. No unrelated process or historical private binary. Account for a proven build-only auxiliary separately. A forced cleanup is never a passing application.
- In a disposable provisioned tree run `cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json`. From the actual artifact and matching dependency file, run the five `fs_root_plan_` controls and six `fs_root_image_` checks, plus the exact ignored packaged-input check `linker::coff::checked_fs::tests::fs_root_release_refuses_a_misordered_set`. A missing set fails the packaged check; it cannot silently count as a pass.
- Build a single CLI with `cargo build --locked --offline -j2 -p wang-cli --bin wang` in the same tree. Freeze the binary, dependency file, recorded release input hashes and actual embedded byte provenance. No alternate CC, relocation override, test flag or cache. Run `openspec validate admit-checked-task-root --strict` and `openspec validate coroutines --type spec --strict` separately.
- Use this CLI with `build-bin crates/wang-aot/tests/fixtures/checked_task_root/<case> --no-plugins --checked-task-root -o <fresh-case-dir>`. Before running a PE independently inspect generated AMD64 relocations, read-only image, role IDs, explicit hooks and absence of ordinary scheduling, test or telemetry routes. Verify the newly linked executable's machine, entry, imports, hash, Console subsystem and matching pack. Run only the new `checked.exe` once per approved case without arguments in an empty directory under a distinct 15-second Job. First deviation stops the gate.

| Case | Source SHA-256 | Expected direct result on intended event |
|---|---|---|
| ready | 07F2D17887DE5813E07C5673B5B9D95E311593D06BFA102D1189421EA51D5183 | rc 0; stdout 42 LF; no stderr |
| abort | 44835335BA3C8779D80A60D3F4509A5A6F1DF03D1EBFC4E40B99A2D40FA3BA27 | rc 1; stdout 43 LF on observed false Join; only `wang: root interrupted` LF on stderr |
| cancel (separate if approved) | 46AC89F62568D99B0A64458799B393D0A62C641E04BE615B20F69F8403D4978F | rc 0; stdout 43 LF on observed false Join; no stderr |

Each manifest SHA-256: `3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26`. A racing true Join may legitimately print 42 on abort or cancellation; it does not satisfy the intended false-Join observation and is not a reason to retry. False Join alone does not distinguish cancellation from failure. No elapsed time, OS process status, stdout line or link digest proves park, cancellation application, T/F/R/N accounting, thread waits or closes. The job only proves process-tree supervision. The old instrumented private run is separate evidence for a different object.

Verify an explicit incompatible option such as `--incremental` rejects before cache use and that an expressly requested ordinary noncandidate does not silently build. Without the new flag the existing ordinary CLI and cache must not request this package. Any absent-package comparison should use a separately identified build or a scoped packaging control, never alter a running compiler's inputs.
