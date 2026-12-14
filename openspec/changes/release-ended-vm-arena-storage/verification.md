# Windows x64 focused End verification

Pending integration. Do not infer a result from the candidate source. Use the CLI built from the integrated checkout and the normal Windows process ownership and timeout rules. Run these commands in the affected group only, under the deadline wrapper. `$wang` is its absolute path. `$out` and `$cold` are fresh, separate absolute scratch directories.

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
