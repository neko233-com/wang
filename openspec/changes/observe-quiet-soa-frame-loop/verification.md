# Windows x64 verification

Base: `bc1e09e010e16a49c6a33e07b4baf511a419a6dd`. NEKO233 only: Windows build 26300, Ryzen 9 7900X3D, MSVC 14.44.35207, direct x64 MSVC Rust toolchain. Compiler build used the unoptimized dev profile. No workspace/full/cross runs, main edits or push; no existing golden changes, new `*.test.wang` cases, or stable gate additions.

## Reproduction

In a Windows x64 MSVC developer PowerShell 7 shell:

```powershell
pwsh -NoProfile -File scripts/build-aot-runtime.ps1
cargo build --locked --offline -j 2 -p wang-cli
target/debug/wang.exe format benchmarks/wang/particle_frame --check
pwsh -NoProfile -File scripts/verify-windows-particle-frame.ps1 -Wang ./target/debug/wang.exe -Measure
```

Only the existing tracked freestanding runtime COFF changed: it was regenerated from the reviewed `runtime.c` + `clock_us.h` and existing chkstk merge using that script. SHA256 `4E7E5E73B074BA3155201BD0029915B3168A7089455ADD6E959C8FEFB3E93F78`. The other generated COFF objects and scratch evidence are ignored. CLI SHA256 `655E48897F096E6812061F478A0BDC7A2467793C402BCA29831E0F15A82E89EE`.

The actual C helper passed 14 exact cases (zero, submicrosecond floor, fast and wide remainder branches, signed saturation):

```powershell
$proof = [IO.Directory]::CreateDirectory((Join-Path $PWD 'target/clock-conversion')).FullName
cl.exe /nologo /O2 /TC crates/wang-aot/tests/fixtures/clock_us_conversion.c "/Fo$proof/clock_us.obj" "/Fe$proof/clock_us.exe"
& "$proof/clock_us.exe"
```

## Functional proof

- Clock source VM, rechecked archive VM and fresh default `bin-aot` PE passed 2,048 nondecreasing reads plus an advance after a sleep; PE returned 0 with no app output and 0 registered Wang arena allocation/free events. The clock image imports exactly `kernel32.dll!QueryPerformanceCounter` and `kernel32.dll!QueryPerformanceFrequency` for this clock; the actual clock-free allocation image imports neither, as read from those PEs by the existing build receipt.
- The hosted Windows override was refused before a pack receipt; the ordinary checked `@Deterministic` clock probe still gives `E_EFFECT_UNPROVEN`. No changes to wall time, deadlines, other target paths, plugin ABI, or scoped task policy.
- Quiet allocation fixture runs each case from the same PE. Common setup and 10,000-frame step path both recorded `alloc_n=54`, `alloc_bytes=5136`, `free_n=6`, `free_bytes=336`. The intentional per-frame buffer control recorded `alloc_n=20054`, `alloc_bytes=1125136`, `free_n=6`, `free_bytes=336`. All complete the same per-row closed-form oracle; source and archive also ran the 10,000-frame quiet mode. This is a zero **increment** for the runtime’s measured native arena events, not zero initialization allocations, free/byte balance, VM allocation coverage, process heap/RSS, or a static NoAlloc certificate.

Actual clock, allocation and timing PEs respectively:

- `F071FB2FB4299292658A3312C5DDDB18EBCF727EFE6AAEE285F6B30C9ACFB90B`
- `91812DA702C0669529926DE8268BDA1E71E8963EDB6319D73C0A23853007DDAE`
- `CE08736D8C808BD14D352AF24F854EA068ACC4AE987497AFB5C8B1982CE29EB6`

## One local timing observation

The script keeps every raw sample in the `timing-*.stdout` files and exact arena/quantile summaries in `arena.json` and `timing.json`. This run is in the ignored local output `build/particle-frame/3f188e68c034432fa9627848b024789d`. The two duration columns index independently sampled loops; they are not interleaved measurements of the same frame. All three checked final states agree with the complete oracle.

| Backend | Work p50 / p95 / p99 / max (µs) | Two consecutive reads p50 / p95 / p99 / max (µs) |
|---|---:|---:|
| Source VM | 1497 / 2020 / 2366 / 4765 | 1 / 2 / 3 / 66 |
| Rechecked archive VM | 1504 / 2086 / 2373 / 10285 | 1 / 2 / 3 / 54 |
| Default Win64 PE | 1 / 1 / 2 / 39 | 0 / 0 / 1 / 1 |

Each column uses 10,000 observations after per-backend warm-up. Native sampling is quantized to integral microseconds; a zero empty-read observation is not zero cost. Time includes instrumentation/scheduling effects and is not a speedup ratio, stable budget, full engine frame rate, collection-pause measurement, or portable latency guarantee.
