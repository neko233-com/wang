# Wang AOT (no plugins) vs Go benchmarks

Reproducible micro-benchmarks comparing three Wang execution paths against Go:

- **Wang AOT** — `wang build-bin --backend native --no-plugins` (native codegen, no hot-plugin host).
- **Wang interpreter** — `wang run`, reference only, **not** an AOT number.
- **Go** — `go build -trimpath -ldflags "-s -w"`, baseline.

wasm is intentionally excluded (single-threaded, cooperative scheduler).

The runner emits four tables: **A** workload time, **B** peak RSS, **C**
concurrency scaling (P = 2/4/8/16), **D** packaging / check / test timing.
Numbers live in [`../docs/benchmarks.md`](../docs/benchmarks.md).

## Layout

```
benchmarks/
├── run.ps1            # one command: build everything, measure, print four markdown tables
├── wang/
│   ├── compute.wang        # integer/float recurrence + modulo
│   ├── strings.wang        # repeated concat + interpolation (naive)
│   ├── collections.wang    # List push + Map set/get
│   ├── recursion.wang      # recursive fib(30)
│   ├── concurrency.wang    # one echo task, channel round trips
│   ├── concurrency_p.wang  # P shared-channel workers (scaling, Table C)
│   ├── json_rt.wang        # JSON stringify -> parse round trip
│   └── alloc.wang          # short-lived string/List/Map churn
├── go/               # Go sources, semantic equivalents (bin/ generated)
└── projects/         # packaging probe projects for Table D1/D2
    ├── m1/           # 1 module
    ├── m10/          # 10 modules
    └── m50/          # 50 modules
```

## Machine (this round)

- OS: Windows 11 专业版
- CPU: AMD Ryzen 7 5800 8-Core Processor (8C / 16T)
- RAM: 2 sticks, 64 GB
- Wang: `wang 0.1.0`, cargo 1.100.1, rustc 1.100.1 (release build)
- Go: `go1.27.4 windows/amd64`

## Methodology

1. Build the Wang CLI once in release mode: `cargo build --release`.
2. `run.ps1` builds each Go binary and each Wang native AOT binary, then runs
   every workload **5 times** (3 builds for Table D1).
3. Each program performs one in-process warm-up round before its timed round;
   the timed section reports an internal `ms=` line (`time.now_ms()` /
   `time.Since`).
4. Time: runner records min / median / max of those 5 internal values; tables
   quote the median with min–max in parentheses.
5. RSS: peak working set sampled by polling `WorkingSet64` (~1 ms) on a
   `Start-Process` that is not awaited; peak = max over 5 runs.
6. Go and Wang AOT run the same default iteration count. The interpreter row
   runs a **scaled-down generated copy** (`build/bench-scale/`) because the
   interpreter is 1–2 orders of magnitude slower; its per-iteration cost is
   **not** comparable to the AOT/Go rows.

## Reproduce

From the repo root:

```powershell
cargo build --release
pwsh benchmarks\run.ps1
```

Flags:

```powershell
pwsh benchmarks\run.ps1 -Runs 3               # fewer timed repetitions
pwsh benchmarks\run.ps1 -BuildRuns 2           # fewer D1 build repetitions
pwsh benchmarks\run.ps1 -SkipInterpreter      # skip the slow interpreter rows
pwsh benchmarks\run.ps1 -InterpreterOnly       # interpreter reference rows only
```

## Known non-comparable / unsupported items

- **collections / alloc** (List/Map): native AOT cannot lower `List<T>` /
  `Map<K,V>` yet. Rows are `[unsupported: List/Map]`; only Go and interpreter
  numbers are shown. No interpreter number is substituted into the AOT cell.
- **json_rt**: native AOT cannot lower the `json` value type yet.
- **strings**: naive repeated concatenation (quadratic on both sides) on
  purpose; measures the string path, not an optimized builder. Wang AOT cannot
  call string methods such as `.len()`, so the Wang side does not report final
  string length. The AOT string churn path shows large RSS this round (see
  docs/benchmarks.md, Table B notes).
- **concurrency**: Wang channels run on the runtime M:N worker pool; Go uses
  goroutines + runtime channels. Scheduling models differ; treat the ratio as an
  order-of-magnitude comparison.
- **Interpreter rows** use a smaller `n` (see table note); compare them only as
  "interpreter vs itself across workloads".
- **D2 standalone check**: every `wang check` command starts a new process
  and does not reuse a source-watch session.
- **AOT observability**: `[blocked]` — native emitted code has no profiler /
  trace / metrics instrumentation. pprof works on the interpreter path only,
  and its worker-task frames are currently dropped (per-Vm isolation).
- Timers are millisecond resolution; very short workloads (fib(30)) carry
  process-launch and timer granularity noise. Defender / process launch adds a
  few tens of ms to short-lived executables.
- AOT closures are `[planned]`; closure-heavy code is not represented here.

## Windows source-watch semantic edits

Run a separate, opt-in checked-publication benchmark with an already built
Wang CLI: `pwsh -NoProfile -File ./benchmarks/watch-semantic.ps1 -Wang ./target/debug/wang.exe`.
It reuses the 50-leaf project as a fixture seed, not the AOT/Go timing
harness. See the [measurement boundaries and full sample receipt](../docs/watch-semantic-windows.md).
