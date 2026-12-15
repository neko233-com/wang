# Observability

Runtime observability in Wang: function profiling (`wang pprof`), in-memory
OpenTelemetry-style metrics and spans, and the bridge to the `wang-otel`
library. This page states what is implemented per backend; anything marked
`[partial]` or `[planned]` must not be described as working.

## Capability matrix

| Signal | Interpreter | AOT native (`build --target native`) | Wasm | Status |
|---|---|---|---|---|
| Function-level inclusive wall-time sampling | Yes, merged across scheduler workers | No instrumentation | No | `[implemented]` (interpreter only) |
| `wang pprof` text report | Yes | n/a | n/a | `[implemented]` |
| `wang pprof --json` (`wang-pprof/1`) | Yes, aggregated function counts | n/a | n/a | `[implemented]` |
| Per-worker sample breakdown (`workers`, per-tag counts) | Core sink `Profiler::workers()` / `worker_samples()`; CLI JSON emits `workers` + `worker_samples` | n/a | n/a | `[implemented]` |
| OTel counter / gauge / histogram (in-memory) | Core `OtelSink` + `wang-otel` library classes | No | No | `[implemented]` (in-memory) |
| OTel span start/end/attributes | Core `OtelSink` + `wang-otel` `Tracer`/`Span` | No | No | `[implemented]` (in-memory) |
| OTLP/JSON serialization | Yes, shape matches `wang-otel::otlp_json` (`resource` / `metrics[]` / `spans[]`) | n/a | n/a | `[implemented]` |
| OTLP collector network export | Native: HTTP/1.1 POST `/v1/metrics`、`/v1/traces`（OTLP/JSON，裸 TCP）；`export_http` 返回两个状态码 | n/a | n/a | `[implemented]` (native only; no batch/retry/TLS) |
| AOT function instrumentation | Recorder source `deploy/aot/wang_aot_profile.{h,c}`; codegen prologue + linker obj injection owned by the AOT lane | Source delivered, not wired | n/a | `[blocked:ownership]` |
| Allocation call stacks / line-level profiling | Not implemented anywhere | Not implemented | Not implemented | `[planned]` |

## pprof cross-worker aggregation

The interpreter records function samples to the sink of the VM that
admitted the job. The sink follows ordinary and detached work, checked
continuations, and work they admit; another VM enabling profiling does not
redirect it. Samples recorded by worker function calls are tagged
`worker-<index>`, and entry VM samples are tagged `main`. Unprofiled VM
sessions do not write to any profiler sink. This does not add timing for
resumed code that does not record a function call.

- Reported entries merge all tags: call counts and inclusive time are summed
  across the main VM and workers.
- The JSON document keeps the `wang-pprof/1` format: `format`, `elapsed_ms`,
  `samples`, `skipped`, `workers`, `worker_samples`, `functions[]`
  (`name`, `calls`, `total_ms`, `avg_us`).
- The per-worker breakdown is emitted in the CLI JSON: `workers` is the number
  of distinct tags, `worker_samples` maps `main` / `worker-<index>` to counts.

### Sample

Four `wang func worker(...)` jobs each call `compute(...)`:

```json
{
  "elapsed_ms": 16.51,
  "format": "wang-pprof/1",
  "functions": [
    { "name": "m0::worker", "calls": 4, "total_ms": 61.16, "avg_us": 15289.03 },
    { "name": "m0::main", "calls": 1, "total_ms": 0.63, "avg_us": 629.20 }
  ],
  "samples": 5,
  "skipped": 0,
  "workers": 5,
  "worker_samples": { "main": 1, "worker-0": 1, "worker-10": 1, "worker-14": 1, "worker-2": 1 }
}
```

`samples = 4 worker + 1 main`, matching the four concurrent jobs;
`workers = 5` keeps the main VM and four worker tags visible.

## OTel bridge

### Core side

`crates/wang-core/src/profiler.rs` defines a lightweight, disabled-by-default
event sink:

- `OtelSink::span_start(name, attrs) -> index`, `span_end(index, status)`
- `OtelSink::counter_inc(name, value, labels)`
- `OtelSink::histogram_record(name, value)`
- `OtelSink::export_json() -> String` — OTLP-ish JSON, no socket opened

When disabled, recording calls do a single relaxed atomic load and allocate
nothing. A process-wide sink is available through `otel_global()`; the
interpreter records a `wang.invocations` counter per function call when the
sink is enabled.

### Library side (`wang-otel`)

Wang code uses the official `wang-otel` library for the public meter/tracer
model: `Meter.counter/gauge/histogram`, `Tracer.start_span`, `Span.set_attr`,
`otlp_json`, and `export_http` (native `Http.Post` to `/v1/metrics` and
`/v1/traces`). The core sink mirrors the same JSON schema so a builtin bridge
can forward interpreter events into the library model without a format
translation layer.

### Minimal program

```wang
import otel;

fn main() {
    let m: otel.Meter = otel.new_meter();
    let c: otel.Counter = m.counter("http_requests");
    c.inc();
    c.add(2);

    let t: otel.Tracer = otel.new_tracer();
    let s: otel.Span = t.start_span("handle-request");
    s.set_attr("route", "/api/items");
    s.end();

    Io.Println(otel.otlp_json(m.collect(), t.collect_spans()));
}
```

Serialized payload (single line, pretty-printed here):

```json
{
  "resource": { "service.name": "wang" },
  "metrics": [
    { "name": "http_requests", "type": "counter", "value": 3 },
    { "name": "latency_ms", "type": "histogram",
      "value": { "count": 2, "sum": 20.5, "min": 8.5, "max": 12.0 } }
  ],
  "spans": [
    { "name": "handle-request", "start_ms": 1796667090996, "end_ms": 1796667090996,
      "duration_ms": 0, "status": "unset", "attrs": { "route": "/api/items" } }
  ]
}
```

## Boundaries

- Profiling/telemetry are opt-in; `wang run` performs no timing or event
  recording unless a sink is enabled.
- pprof time is inclusive wall time, not CPU time. Blocking a worker in a
  `sleep_ms` is charged to that function.
- Builtins are not separate rows; their time is attributed to the calling
  Wang function.
- The OTel sink is in-memory until `export_http` pushes it. Native HTTP/JSON
  export exists; there is no batching, retry, TLS, gRPC, or collector-side
  tail sampling yet.
- AOT binaries carry no profiling or telemetry instrumentation today. The
  planned insertion points (entry/exit trampoline, shared sink symbol) are
  recorded in the lane report; the AOT lane owns that implementation.
- Wasm skips the native scheduler and the shared sink aggregation.

## Related

- [`pprof.md`](pprof.md) — `wang pprof` usage and sampling semantics
- [`runtime-analysis`](../openspec/specs/runtime-analysis/spec.md) — `wang analysis` heap/stack snapshots
- [`libraries.md`](libraries.md) — official library list (`wang-otel`, `wang-prometheus`)
