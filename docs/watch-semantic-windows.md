# Windows semantic edits to checked source-watch publication

This opt-in benchmark measures real changes to a Wang dependency function's
returned value. It does not count an unchanged syntax or semantic-cache hit
as a checked rebuild, and it does not establish the PLAN incremental p95
target on a real application.

## Reproduce

Use an existing Windows x64 Wang compiler with the source-watch telemetry.
No Go, SDK, network, package installation or native build is needed by the
runner.

```powershell
pwsh -NoProfile -File ./benchmarks/watch-semantic.ps1 -Wang ./target/debug/wang.exe
```

The runner prints the receipt path in a fresh temporary directory. The default
three warm-up edits are excluded from the 25 measured edits; `-Warmup`
and `-Samples` are bounded. The versioned fixture derives from the checked-in
`benchmarks/projects/m50` seed, adds fixed checker load without changing
the original project, and runs with an isolated package home. It reads
normal compiler telemetry with the default watch polling unchanged.
The successful run exits through a final valid edit; on failure or timeout
the harness stops only its own process and does not emit a successful receipt.

Each meaningful edit must reparse exactly the changed dependency, recheck
the full graph, publish, and produce the same result as a fresh Wang process
running the same files. Hot visit counts also prove that one VM stays alive
and the ill-typed control does not run. The control must fail in both
processes, recover on the last valid bytes, and produce no rebuild for an
mtime-only change. Neither restoration nor shutdown is timed.

## Observed Windows x64 receipt

Exact source `0fe210b174c95c4f2b4fdd22a066533a00cc4c80`, built with
`cargo build --locked --offline -p wang-cli --bin wang` (MSVC debug,
debuginfo disabled). [Full JSON receipt](watch-semantic-windows-phase16.json)
includes the compiler and fixture hashes, all timings and checks. The
`m50-semantic-v1` fixture includes 51 modules, 6,863 source lines and
203,593 source bytes. All 25 timed edits produced one semantic check, one
parse miss, 50 syntax hits and an equal fresh-process result; none were
semantic hits.

| Measurement | p50 | p95 |
|---|---:|---:|
| Detected edit to checked publication, Wang's internal timer | 59 ms | 83 ms |
| Atomic edit to observed publication, external wall time | 143.993 ms | 162.558 ms |
| Fresh process: startup, checking, executing and exit | 111.062 ms | 135.982 ms |

Nearest ranks are computed from every measured sample, with no outlier
filtering or timing threshold. In the second series, time also includes the
file replacement, wait for the poll, and receipt of the log line. Neither
of the first two series measures VM installation, which is verified
separately via stdout. The third series is not cold filesystem I/O and
has different start/end events. Edits are serial and paired with a fresh
process before the next edit, not randomized across poll phases. This is
one debug run on a generated local fixture, not a cross-platform check,
a shipping application, a compiler-wide speedup, or a stability gate.
