# Focused Windows x64 verification plan

Pending measurement. Use a single default CLI with the matching
`runtime-sync-x64-windows.obj` built from this candidate. Pin the four
runtime objects, CLI, source, archive, native manifest and PE by digest.
Do not run the fixture on an old image.

Copy only `tests/wait-group-zero.test.wang` to a fresh `main.wang`.
Use bounded process-tree ownership and preserve both streams:

1. `wang run main.wang`.
2. `wang build-lib main.wang -o program.wanglib`. Inspect ABI 2 and the
   entry source bytes.
3. `wang build-bin main.wang --no-plugins -o native`. Check the native
   manifest and AMD64 image, not just a successful builder exit.
4. Remove the temporary loose source from consideration. In a fresh
   directory with only the archive and a separate cache, run
   `wang run program.wanglib`.
5. Execute the linked PE from a separate empty directory.

Expect all five exits to be zero. All three executions must print only
`wait group zero: 2 observers\n` on stdout. Permit the normal archive
installation line only on cold stderr. Require both pipe EOFs and
natural process-tree drain. Worker launch order is not evidence that
both observers slept before completion.

Run `openspec validate observe-wait-group-zero --strict` and
`openspec validate stdlib-sync --type spec --strict`. No full suite,
wall-clock bound, old unsupported input, or cross-platform run.

## Measured result — Windows x64

The five steps above passed on `906cdc6f60cdcda631e9d05f338cede8fb0463dd`
(tree `f0150b08ec30df725702dc3097c48ff7f84a3ccb`). Both scoped strict
validations passed. All digests below are SHA-256.

### Source and object identity

The exact `sync_runtime.c` from `3c70d17f2ea3aa795ecfb8d441445cc6d8bf4de2`
also matched this combined tree byte for byte:
`698E5EA16838A4C74A9E56E9C7BAEF3423D435719C82DC0385CE019D7F0DB037`.
Only Sync was compiled in that isolated MSVC x64 step (19.44.35228.0,
SDK 10.0.26100.0), using the runtime script's flags:

```text
cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /std:c11 /experimental:c11atomics <absolute-source> /Fo<private-object>
```

The COFF is AMD64 (8664), 175 sections, 581 symbol records and 461
relocations. All 27 `syncrt_` and eight auxiliary external definitions
kept their names and COFF types. Only `GetLastError` was added to the
undefined symbols. Add and Done reference the exclusive SRW operations
and wake-all; Wait references those lock operations, the condition
variable sleep, monotonic ticks and error check, not the event wait.
The shared BSS grew from 22,528 to 28,672 bytes. Its wait-group array
occupies offsets [12,288, 18,432), adding 6,144 bytes for the same 256
slot indices, not another allocation budget.

The compiler (PID 82856) exited 0 with both pipe EOFs and empty stderr.
Its Job did **not** drain naturally: the verified member `vctip` (PID
96036) was still present after the eight-second tail. Only that owned
Job was stopped (Active 1 to 0). The wrapper reported residual cleanup;
the emitted object was frozen without a second compilation.
Object/cleanup index: `C7E450E20CF9E2C0E8BD504B06D1F923BB99B07BAA7E89BD3E11960600F03518`.

### Shared default executable

One `cargo build --locked --offline -j 2 -p wang-cli --bin wang --message-format=json-render-diagnostics`
produced the rebuilt CLI (Cargo `fresh=false`) (PID 30836, 26,076 ms). The
combined candidate used its separately matched copy-guard Types object;
FS and Log were unchanged. Each complete object was located and hashed
inside the frozen executable, not inferred from its filename.

| Object | CLI byte offset | SHA-256 |
| --- | ---: | --- |
| FS | 24429698 | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| Log | 24576038 | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| Sync | 24628523 | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| Types | 24662470 | `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |

- Types marker: `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`.
- CLI: `365717840C505839C9400890BC0B8A3A6C4237E78C51038B99846BB4008476EA`.
- Dependency file: `5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1`.

### Positive case and scope

| Step | PID | Elapsed ms | Result |
| --- | ---: | ---: | --- |
| Source VM | 124964 | 772 | 29 bytes |
| Build library | 93428 | 67 | ABI 2, two modules |
| Build binary | 66164 | 125 | AMD64, plugins off |
| Isolated archive | 77048 | 59 | 29 bytes |
| Linked executable | 112556 | 131 | 29 bytes |
| Strict change | 95360 | 628 | valid |
| Strict stdlib-sync | 117012 | 485 | valid |

The archive contained these exact sources and one checked link from
`main.wang` via `sync` to `deps/pkg0/sync.wang`:

- Entry: `546F0B3619BFA6F1C7F3C56D3EF9581C04C6D8EEE0E5CF4A3D5B6EFCF815D2EB`.
- Library: `047FB6B912B14FDB830C950A22A0EF06A9EB688FC6C27FF5B33EFFD3076038BE`.
- Archive (11,097 bytes), identical in the source-free cold directory:
  `0323CCBDE89964AC78052CD4F109E1A64FA51B9538DE81DCF6268E74702F6A9B`.
- Native manifest: `769CF87B803973D22921801785D0277A96CD3021CD7EAC633D3F34AC33FC9CE8`.
- Executed PE (45,568 bytes): `0CC6FC3E3877B00C3F4ADC577779E83A96602B0D59E92F5322CE7DE007A56461`.

The three executions emitted exactly `wait group zero: 2 observers\n`
(`10B73964965BDF2CA3FADE25E6584429073436F72D7819116687EB78590F4CE9`).
Only the cold run emitted stderr, the normal two-module install line.
Each step had a private cache. The CLI build and these seven Jobs were
enrolled before execution, bounded and exited 0 with both EOFs and
natural final Active 0. The cold and PE Jobs briefly showed Active 1
at root exit; neither needed forced cleanup. Combined evidence index:
`4B8EA22C4CFFC4061E74A07C737842EE8F8AD7458EE34153E391141A696A77F6`.

The sample observes initial and repeated zero, nonzero timeouts, reuse
and a balanced 2^32 increment/decrement. Two joined tasks independently
observe completion and the published atomic value 37. The run establishes
neither simultaneous sleep nor a particular schedule, latency, CPU
utilization or completeness of task and memory-order semantics.
