# Wang vs Go benchmarks

Measured 2026-12-07 on Windows 11, AMD Ryzen 7 5800 (8C/16T), 64 GB RAM.
Wang `target/release/wang.exe` (Rust 1.?? release build), Go 1.27.4 windows/amd64.
Each row is the median of 3–5 runs after warm-up unless noted. Sizes use MB with two decimals.

## Results

| Benchmark | Wang | Go | Ratio |
|---|---:|---:|---:|
| CPU loop, 10,000,000 dependent `sum = sum*31 + i`, interpreter | 4,225 ms | 7 ms | 604× slower |
| CPU loop, 1,000,000,000, AOT (`build-bin --no-plugins`) | 1,166 ms wall | 771 ms wall | 1.51× slower |
| Spawn 1,000 coroutines + one channel send each | 7 ms | 1 ms | 7× slower |
| Channel ping-pong, 10,000 round trips | 28 ms | 5 ms | 5.6× slower |
| Channel ping-pong, 200,000 round trips | 604 ms | 123 ms | 4.9× slower |
| Channel ping-pong, 200,000, `build-cpp` native | 300–313 ms | 123 ms | 2.4–2.5× slower |
| Spawn 1,000 coroutines + one channel send, `build-cpp` native | 7–9 ms | 1 ms | 7–9× slower |
| Channel ping-pong, 200,000, `build-bin` Cranelift AOT | 137–141 ms | 123 ms | 1.1–1.15× slower |
| Spawn 1,000 coroutines + one channel send, `build-bin` Cranelift AOT | 7–9 ms | 1 ms | 7–9× slower |
| Peak RSS, 200,000 ping-pong | 10.48 MB | 9.74 MB | +0.74 MB |
| Peak RSS, 1e9 AOT CPU loop | 7.20 MB | 9.03 MB | −1.83 MB |
| Binary, hello AOT `--no-plugins` | 0.14 MB | 1.59 MB | 11× smaller |
| Binary, hello AOT with plugin host | 3.48 MB | 1.59 MB | 2.2× larger |
| Binary, hello self-contained VM bundle | 10.37 MB | 1.59 MB | 6.5× larger |
| Startup, median of 30 runs | 53.07 ms (bundle) / 53.57 ms (AOT) | 58.97 ms | comparable |

The 1e9 AOT rows include about 50 ms of Windows process creation and Defender
scanning; the in-process loop is roughly 1.1 s vs Go's 0.69 s. Startup on this
machine is dominated by process launch, not Wang initialization.

## What the numbers mean

- **AOT compute is in the same class as Go.** Cranelift emits straightforward
  scalar code with no bounds checks in this loop; 1.5× is the expected gap
  between a small AOT backend and Go's optimizing compiler.
- **Message passing is 5–6× slower than Go.** Channels use a global registry,
  `Mutex` + `Condvar`, and `SendValue` marshalling. This is usable for game
  backend business events, but not for a high-frequency lock-free gateway.
- **The interpreter is a development and hot-reload runtime, not a compute
  runtime.** A 600× gap on a tight integer loop is expected; keep hot paths in
  AOT or move them into native builtins.
- **Spawn is relatively cheap** because the scheduler submits to a growable M:N
  pool instead of creating an OS thread per task, but every scheduled task
  still constructs and loads a fresh `Vm`. The 1,000-task result includes that
  cost.
- **AOT binaries are smaller than Go** when plugins are disabled. The plugin
  host is the price of hot-loading; gateways that do not need it should build
  with `--no-plugins`.
- **Cranelift AOT now lowers Channel/Task/Cancellation natively.** `build-bin`
  no longer falls back for these primitives; `wang func` and `task.launch` run on
  the AOT runtime's M:N worker pool, and blocking channel/task waits participate
  in cooperative cancellation. `build-cpp` remains the full-language path when
  `class`, collections or reflection are required.

## Reproduce

```powershell
# Wang interpreter
.\target\release\wang.exe run benchmarks\wang\cpu.wang
.\target\release\wang.exe run benchmarks\wang\spawn.wang
.\target\release\wang.exe run benchmarks\wang\pingpong.wang

# Go
$env:Path = "C:\Users\14170\Tools\go\bin;$env:Path"
go build -trimpath -ldflags "-s -w" -o benchmarks\go\bin\cpu.exe benchmarks\go\cpu.go
.\benchmarks\go\bin\cpu.exe

# AOT (needs MSVC on PATH; use vcvars64.bat)
target\release\wang.exe build-bin benchmarks\wang\cpu_aot_big.wang -o build\bench-cpu-aot-big --no-plugins
.\build\bench-cpu-aot-big\cpu_aot_big.exe
target\release\wang.exe build-bin benchmarks\wang\pingpong_aot.wang -o build\bench-aot-pingpong --no-plugins
.\build\bench-aot-pingpong\pingpong_aot.exe
target\release\wang.exe build-bin benchmarks\wang\spawn_aot.wang -o build\bench-aot-spawn --no-plugins
.\build\bench-aot-spawn\spawn_aot.exe
```

`benchmarks\run.ps1` runs the interpreter and Go rows and prints a table; AOT
rows require a working C toolchain and are reproduced with the command above.

## Caveats

- Go rows use `-trimpath -ldflags "-s -w"`; Wang AOT uses the same `build-bin`
  defaults shown above.
- RSS is sampled every 2–5 ms, so short-lived peaks may be missed.
- The machine has 16 hardware threads; native Wang coroutines use all of them.
  Results on 4C/8T laptops will differ, especially for spawn and ping-pong.
- wasm is single-threaded and is not included in these numbers. Its channel
  receive/join paths are cooperative and reject operations that would block.
