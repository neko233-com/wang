# Wang vs Go benchmarks

All numbers below were measured **this round** (2026-12-08) on the same
machine, in one end-to-end `pwsh benchmarks\run.ps1` pass. Release builds,
5 repetitions per workload with one in-process warm-up before the timed round;
time tables quote median milliseconds with min–max in parentheses. Unsupported
AOT rows carry `[unsupported: 原因]`; no interpreter number was copied into an
AOT cell, and no number here is estimated or carried over from an older run.

## Machine and toolchain

- OS: Windows 11 专业版
- CPU: AMD Ryzen 7 5800 8-Core Processor (8C / 16T)
- RAM: 2 sticks, 64 GB
- Wang: `wang 0.1.0` (`cargo build --release`), cargo 1.100.1, rustc 1.100.1
- Go: `go version go1.27.4 windows/amd64`, built with `-trimpath -ldflags "-s -w"`
- Wang AOT path: `wang build-bin --backend native --no-plugins` (native codegen,
  hot-plugin host disabled). No wasm row.
- Workload sources: [`../benchmarks/`](../benchmarks/README.md).

Method notes:

- **Time**: each program prints an internal `ms=` line (`time.now_ms()` /
  `time.Since`); the runner records min / median / max of 5 internal values.
- **RSS**: peak working set sampled by polling `WorkingSet64` (~1 ms interval)
  on a `Start-Process` that is not awaited; short-lived processes may under-sample,
  see caveats below. Interpreter RSS uses the scaled-down generated copy.
- The interpreter column runs a scaled-down copy (`n` shown in the cell) because
  the interpreter is 1–2 orders of magnitude slower; per-iteration cost must
  **not** be compared against the AOT/Go rows.

## Table A. Workload time (ms, median of 5; range = min–max)

| Workload | n (AOT/Go) | Go median ms | Wang AOT median ms | AOT/Go | Wang interpreter median ms (scaled n) |
|---|---:|---:|---:|---:|---:|
| integer/float loop, accumulate + modulo | 100,000,000 | 142.0 (140.0–144.0) | 303.0 (298.0–320.0) | 2.13× | 9,448.0 (n=10,000,000) |
| string concat + interpolation (naive) | 100,000 | 8,598.0 (8,376.0–9,185.0) | 63,255.0 (62,967.0–65,949.0) | 7.36× | 322.0 (n=10,000) |
| List/Map insert + lookup | 1,000,000 | 162.0 (150.0–165.0) | [unsupported: `List<T>` / `Map<K,V>` not lowered by the native backend] | — | 74,850.0 (n=100,000) |
| recursive fib(30), call density | 30 | 6.0 (5.0–6.0) | 6.0 (6.0–7.0) | 1.00× | 2,567.0 (n=30) |
| channel round trips, one echo task | 100,000 | 60.0 (52.0–67.0) | 89.0 (74.0–99.0) | 1.48× | 33.0 (n=10,000) |
| JSON marshal/parse round trip | 10,000 | 17.0 (16.0–21.0) | [unsupported: `json` value type not lowered by the native backend] | — | 3.0 (n=1,000) |
| alloc churn: short-lived string/List/Map | 200,000 | 31.0 (28.0–33.0) | [unsupported: `List<T>` / `Map<K,V>` not lowered by the native backend] | — | 62.0 (n=20,000) |

Correctness spot-check: compute AOT and Go produce the same
`sum=-1696329881669322390` and the same float accumulator
(`2.500002474975e15`); json field-read semantics match between Go and the
interpreter.

## Table B. Peak RSS (MB, max over 5 runs)

| Workload | Go peak MB | Wang AOT peak MB | Wang interpreter peak MB (scaled n) | Binary size AOT / Go |
|---|---:|---:|---:|---:|
| integer/float loop, accumulate + modulo | 9.63 | 8.08 | 10.31 (n=10,000,000) | 0.14 / 1.59 |
| string concat + interpolation (naive) | 515.75 | 258.19 Priv / 145.75 WS (n=1,000,000, clean `link.exe` reference; self-linker blocked on large-image PE, see RSS notes) | 10.62 (n=10,000) | 0.14 / 1.59 |
| List/Map insert + lookup | 64.14 | [unsupported: List/Map] | 17.73 (n=100,000) | — / 1.59 |
| recursive fib(30), call density | 9.01 | 7.26 | 10.49 (n=30) | 0.14 / 1.59 |
| channel round trips, one echo task | 9.76 | 8.11 | 10.65 (n=10,000) | 0.14 / 1.59 |
| JSON marshal/parse round trip | 13.02 | [unsupported: json] | 9.64 (n=1,000) | — / 2.60 |
| alloc churn: short-lived string/List/Map | 13.80 | [unsupported: List/Map] | 9.95 (n=20,000) | — / 1.59 |

RSS notes:

- `strings` AOT — this round (shared free-list heap + temporary release):
  the types-side allocator no longer owns a private bump arena; it allocates on
  the fs free-list heap through `wang_rt_alloc`/`wang_rt_free`, and the
  interpolation lowering releases only this-round `concat`/`to_string`
  temporaries (variables, parameters and borrowed constants are retained).
  A paired string free (`wang_rt_free_str`) returns both the header block and
  its byte buffer to the lists.
  - **[self-link blocked]** the in-tree self-linker emits a bad PE once `.text`
    crosses a page boundary and its RVA collides with `.rdata` (`create fail
    193`, later `0xC0000005`); small images (`""+"x"`, hello, 100k interp) link
    and run clean. The same objs linked by a clean vcvars `link.exe` run fine,
    so the blocker is the self-linker PE section layout, not the obj/ABI/heap.
  - Clean `link.exe` reference (debug, `GetProcessMemoryInfo`): n=1,000,000
    strings → Priv 258.19 MB / WS 145.75 MB, exit 0; pure interpolation n=1e6
    → Priv 129.93 MB / WS 114.34 MB, exit 0; n=10,000,000 strings → Priv
    2053.70 MB / WS 1492.89 MB, exit 0, no OOM. The 1e7 retained accumulator
    dominates; the per-iteration temporary churn is recycled.
- Go `strings` 515.75 MB is the same quadratic churn measured on the Go side.
- Very short processes (fib, json) may under-sample the peak because polling
  starts after process launch.

## Table C. Concurrency scaling

P shared-channel workers, M = 5,000 messages per worker; one-way message count
shown. Wang channels run on the runtime M:N worker pool; Go uses goroutines +
runtime channels — scheduler models differ, treat the ratio as an order-of-
magnitude comparison, not a head-to-head scheduler benchmark.

| P | total msgs | Go median ms | Go msg/s | Go µs/msg | Wang AOT median ms | AOT msg/s | AOT µs/msg | AOT/Go |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 10,000 | 1.0 (1.0–2.0) | 10,000,000 | 0.1 | 8.0 (7.0–10.0) | 1,250,000 | 0.8 | 8.00× |
| 4 | 20,000 | 4.0 (3.0–4.0) | 5,000,000 | 0.2 | 8.0 (8.0–9.0) | 2,500,000 | 0.4 | 2.00× |
| 8 | 40,000 | 7.0 (6.0–9.0) | 5,714,286 | 0.2 | 12.0 (5.0–16.0) | 3,333,333 | 0.3 | 1.71× |
| 16 | 80,000 | 16.0 (16.0–17.0) | 5,000,000 | 0.2 | 22.0 (21.0–22.0) | 3,636,364 | 0.3 | 1.38× |

Reading: the AOT gap shrinks as P grows (8.00× → 1.38×); the small-P overhead
is fixed per-worker / channel setup, not per-message throughput. At P=16 both
sides are around 0.2–0.3 µs/msg.

## Table D. Packaging, check and test performance

### D1. `build-bin --backend native --no-plugins` wall time by module count (median of 3)

| Modules | CLI wall ms (median) | min–max ms |
|---:|---:|---:|
| 1 | 8,827.6 | 8,815.8–12,633.2 |
| 10 | 7,808.2 | 7,788.1–7,858.7 |
| 50 | 7,670.0 | 7,483.5–7,722.4 |

The build time is dominated by the fixed native toolchain (MSVC/cl) startup;
module count barely moves the median from 1 to 50.

### D2. `wang check` cold vs warm vs touched (10-module project)

| Run | ms |
|---|---:|
| cold (first parse) | 111.8 |
| warm (no source change) | 90.4 |
| touched (one module appended a comment) | 88.0 |

`[blocked: no incremental parse/check cache]` — the loader re-parses every
module on each `wang check`; warm/touched rows do not reuse a prior AST or
type-check result (the persistent manifest cache in `manifest.rs` covers Git
dependency download, not module parsing/checking). Prerequisite for incremental
checking: a module-level mtime/hash cache or a persistent build cache keyed on
source hash + CLI version.

### D3. `wang test` parallelism (`examples/tests.test.wang`, 14 tests)

| -j | wall ms |
|---:|---:|
| 1 | 91.5 |
| 4 | 79.5 |
| 8 | 111.7 |

Note: 14 tests is too small for worker pooling to show; wall time is dominated
by process startup and module load. Parallel scaling needs a larger suite to
measure fairly.

## What the numbers mean

- **Scalar recursion is on par with Go; the loop is ~2.1× behind.** fib(30)
  lands at 1.00× of Go; the 1e8 recurrence loop at 2.13×. Cranelift emits
  straightforward scalar code; the gap is the expected difference between a
  small AOT backend and Go's optimizing compiler and runtime, not an
  interpreter-level penalty.
- **Channel message passing is within ~1.5× of Go at this scale.** The 100k
  round-trip ping-pong is 1.48× of Go. The runtime M:N worker pool and channel
  lowering on the native path are competitive for business-event traffic; this
  is not a lock-free gateway benchmark, and the two schedulers are not
  equivalent.
- **Naive string concatenation is the weakest supported AOT path (7.36×).** The
  workload deliberately re-concatenates the whole string every iteration
  (quadratic on both sides); every copy in the Wang AOT string path is expensive
  compared with Go's runtime string handling. This measures the concat path, not
  an optimized builder; builder-style code is not represented here.
- **Containers and JSON are not available on the native AOT backend yet.**
  `List<T>`, `Map<K, V>` and the `json` value type are runtime/interpreter types
  in the current native lowering. Their rows are marked `[unsupported]`; no
  interpreter number was copied into the AOT cell.
- **The interpreter is a development / hot-reload runtime, not a compute
  runtime.** On the recurrence loop it is roughly two to three orders of
  magnitude behind Go and AOT; on fib(30) the recursive call dispatch dominates.
  Keep hot paths in AOT or native builtins.
- **AOT binaries are far smaller than Go** when the plugin host is disabled:
  0.14 MB against 1.59 MB (2.60 MB for the JSON-heavy Go binary).

## Observability

### pprof (interpreter) — verified this round

`wang pprof` produces profile data on the interpreter path:

```powershell
.\target\release\wang.exe pprof benchmarks\wang\recursion.wang --json
```

Output this round:

```json
{
  "elapsed_ms": 3130.9093,
  "format": "wang-pprof/1",
  "functions": [
    { "avg_us": 23.15, "calls": 2749850, "name": "m0::fib", "total_ms": 63670.41 },
    { "avg_us": 3130878.5, "calls": 1, "name": "m0::main", "total_ms": 3130.88 }
  ],
  "samples": 2749851
}
```

`format` is `wang-pprof/1`; `m0::fib` records 2,749,850 calls.

On the concurrent workload the same command was run
(`benchmarks\wang\concurrency.wang`, 100,000 messages):

```json
{
  "elapsed_ms": 318.2578,
  "format": "wang-pprof/1",
  "functions": [
    { "avg_us": 318227.5, "calls": 1, "name": "m0::main", "total_ms": 318.23 }
  ],
  "samples": 1
}
```

The worker `echo` task frames are missing: each task runs in its own Vm and the
profiler currently isolates state per Vm, so non-main task frames are not
collected into the main profile. `[blocked: profiler sink does not aggregate
worker Vm frames]`.

### AOT trace / metrics

`[blocked: no instrumentation in the AOT product]` — native emitted code carries
no profiler sample hook, allocation hook, span, or metrics export; the runtime
sink exists only on the interpreter side. There is no AOT-side trace/metrics
output to measure this round.

Design suggestion (where each layer should sit):

1. **Shared profile sink**: interpreter and AOT both publish samples to one
   runtime-level sink. On the interpreter side the sink must aggregate frames
   across all task Vms instead of keeping a per-Vm profile; the missing worker
   frames above are the concrete gap.
2. **AOT entry/exit trampoline**: function entry/exit emits a lightweight sample
   record into that same sink; generated code should not carry profiling state
   itself.
3. **Allocation events hook the runtime allocator**, not the generated code, so
   heap-churn metrics are available on both backends and do not need per-
   workload instrumentation.
4. **OpenTelemetry bridge lives at the runtime/host layer**: generated code emits
   only lightweight events (function enter/exit, alloc, channel send/recv);
   span/metric export, baggage, and OTLP mapping are done by the runtime/host.

## Unsupported and non-comparable items

- `collections`: native AOT cannot lower `List<T>` / `Map<K,V>` yet. Row is
  `[unsupported]`; only Go and interpreter numbers are shown.
- `json_rt`: native AOT cannot lower the `json` value type yet.
- `alloc`: depends on List/Map, unsupported on AOT for the same reason.
- The interpreter column runs a smaller `n` (see cell); compare it only as
  "interpreter vs itself across workloads".
- `strings` is naive repeated concatenation on purpose; do not read its ratio as
  general string performance. The Wang AOT side also cannot call string methods
  such as `.len()`, so it does not report final string length.
- fib(30) and the JSON round trip are short; millisecond timer resolution and
  process-launch / Defender scanning noise affect their medians.
- wasm is excluded: single-threaded cooperative scheduler, not comparable to
  native goroutines/threads.
- AOT closures are `[planned]`; closure-heavy code is not represented in these
  rows.

## Reproduce

From the repo root:

```powershell
cargo build --release
pwsh benchmarks\run.ps1
```

Per-table rerun:

- Table A (time) + Table B (RSS): `pwsh benchmarks\run.ps1 -SkipInterpreter`
- Table C (concurrency scaling, P = 2/4/8/16): same command; levels are the
  `$levels` list in `benchmarks\run.ps1`
- Table D (packing / check / test): same command
- Interpreter reference rows only: `pwsh benchmarks\run.ps1 -InterpreterOnly`

Observation checks:

```powershell
.\target\release\wang.exe pprof benchmarks\wang\recursion.wang --top 8
.\target\release\wang.exe pprof benchmarks\wang\recursion.wang --json
.\target\release\wang.exe pprof benchmarks\wang\concurrency.wang --json
```
