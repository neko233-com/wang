# Windows x64 focused End verification

Use the CLI built from the integrated checkout and the normal Windows process ownership and timeout rules. Run these commands in the affected group only, under the deadline wrapper. `$wang` is its absolute path. `$out` and `$cold` are fresh, separate absolute scratch directories.

```powershell
cargo test --locked --offline -j 2 -p wang-core --lib arena_one_hundred_thousand_allocations_bulk_release -- --nocapture
cargo test --locked --offline -j 2 -p wang-core --test checked_arena_lifetimes
$case = 'tests/checked-arena-lifetimes.test.wang'
& $wang format $case --check
& $wang check $case --json
& $wang run $case
& $wang build-lib $case -o "$out/frame.wanglib"
Copy-Item -LiteralPath "$out/frame.wanglib" -Destination $cold
Push-Location $cold
try { & $wang run ./frame.wanglib } finally { Pop-Location }
& $wang build $case --no-plugins -o "$out/native"
& $wang run examples/gc.wang
& $wang run examples/ownership_arena.wang
& $wang run examples/stdlib_ext.wang
openspec validate release-ended-vm-arena-storage --strict
openspec validate ownership-memory --type spec --strict
```

- Require the Rust VM test to execute once, not filter to zero. It drives 100,000 real Alloc calls, holds the first reference through growth, and checks a live alias's capacity before and after End. Weak counts must change 1→0 for a frame-only value and 2→1→0 for a value with an external owner. The checker group must reject ended uses by diagnostic only. Never run those rejected programs.
- Require `wang-check/1`, success with no diagnostics, and an archive-only cold working directory before its run. With no native compiler override, inspect `native/wang.pack.json` for `target=bin-aot` and `retention.pe_runtime`; verify the declared image is AMD64 PE, then run that image directly. Source, cold and PE must each write `checked local arena lifetimes passed` plus LF, including the 33rd and 65th slots, empty and repeated End, and an independent live frame.
- Check the memory and platform smoke outputs in the developer gates. The mixed string example is VM-only. Neither PE output nor general runtime allocation counters establish VM capacity, OS memory return or zero allocation.

## Integrated result

At [candidate `1d1b212`](../bind-win64-types-inputs/verification.md), the seven targeted checker/lifetime cases passed. Ended-access negatives were checked without running the rejected sources. The one exact VM test ran 100,000 allocations, observed capacity 131,072 before End and 0 after End through a live alias, and asserted both strong-count sequences via weak references.

The unchanged shared fixture (`C438C2FF2625874E79643C527093788F072495D82DCF0C852222B2B19A330686`) passed formatting and `wang-check/1` with no diagnostics. Its main calls all three local controls. Source, a fresh directory initially containing only an ABI 2 archive with the one exact source, and the real Win64 PE each emitted `checked local arena lifetimes passed` and LF (37 raw bytes, SHA-256 `64FF7BD5F9D19B524629104403D6181F26590AC1BB102FB79FAB6B55DF4A1161`). Archive installation was reported separately on stderr.

- Archive SHA-256: `F8F4C5EC3CFD8A1A93AD6657058BFC7D3AFBF12C50395D6325116167E0B4741F`.
- Self-linked `bin-aot` AMD64 PE, no plugins, SHA-256: `4FE9FF05D561F5044BAB4FFEF0AAAFB0DC20D1BAF97B63444F09E5228E653D42`. The import table includes GetProcessHeap, HeapAlloc and HeapFree from kernel32; allocation counts come only from the [dedicated native fixture](../return-win64-arena-slots/verification.md).
- Three separate VM smokes passed: `gc` (1 child, plain length 2), `ownership_arena` (two strings, independent inner length 1, final length 0) and `stdlib_ext` (UUID shape and final success). No claim of general cycle collection or OS memory return.
