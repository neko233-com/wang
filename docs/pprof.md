# `wang pprof`

`wang pprof` runs a Wang program under the interpreter's built-in function
profiler. It is an inclusive-time profiler: every `Vm::invoke` records one
sample for the function, so recursive calls are counted per invocation and a
caller's total includes callees.

```powershell
wang pprof .
wang pprof examples\Tour.wang --top 10
wang pprof examples\Tour.wang --json
wang pprof examples\Tour.wang --json --sample-rate 0.2
```

`--sample-rate <rate>`（默认 1.0）确定性抽样：保留 `1/ceil(1/rate)` 次调用，
其余在锁外直接跳过；JSON 里 `skipped` 给出被跳过的调用数。

Text output:

```
profile: 0.79 ms wall, 2 call sample(s), 2 function(s)
function                                          calls     total ms       avg us
m0::main                                              1        0.701      700.900
m0::greet                                             1        0.011       11.500
```

JSON output uses `"format": "wang-pprof/1"` and contains `elapsed_ms`,
`samples`, and a `functions` array with `name`, `calls`, `total_ms`, `avg_us`.

## Cross-worker aggregation

Each profiled VM creates its own sink. Work admitted from that VM, including
`wang func` and `Task.Launch` and their descendants, carries that sink to the
worker. Calls recorded there are tagged `worker-<index>`; the entry VM is
tagged `main`. Unprofiled work and other VM sessions do not affect the report.
Starting a fresh profile does not reassign previously admitted work. This
does not add timing for resumed code that does not record a function call.

- Call counts and inclusive time are summed across all tags.
- CLI JSON emits `workers` (distinct tag count) and `worker_samples`
  (per-tag counts: `main`, `worker-<index>`); core exposes the same through
  `Profiler::workers()` / `worker_samples()`.

## Semantics and limits

- Profiling is opt-in; normal `wang run` has no timing instrumentation.
- Samples are wall-clock inclusive time, not CPU time. A blocking `sleep_ms`
  inside a function is counted in that function.
- Builtins are not separate rows; time spent in a builtin is attributed to the
  Wang function that called it.
- The profiler has no sampling thread and no allocation call stacks. It answers
  "which Wang function is slow", not "which source line allocated".
- `--top 0` prints every profiled function. `--json` is intended for CI artifacts
  and external tooling.

## Related

- Call depth limit and runtime errors: [`language-reference.md`](language-reference.md)
- AOT parity: the profiler is interpreter-only today; Cranelift output is not
  instrumented.
