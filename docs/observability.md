# Observability

Runtime observability in Wang: function profiling (`wang pprof`), in-memory
OpenTelemetry-style metrics and spans, and the bridge to the `wang-otel`
library. This page states what is implemented per backend; anything marked
`[partial]` or `[planned]` must not be described as working.

## Capability matrix

| Signal | Interpreter | AOT native (`build-cpp`) | Wasm | Status |
|---|---|---|---|---|
| Function-level inclusive wall-time sampling | Yes, merged across scheduler workers | No instrumentation | No | `[implemented]` (interpreter only) |
| `wang pprof` text report | Yes | n/a | n/a | `[implemented]` |
| `wang pprof --json` (`wang-pprof/1`) | Yes, aggregated call tree + counts | n/a | n/a | `[implemented]` |
| Per-worker sample breakdown (`workers`, per-tag counts) | Core sink exposes `Profiler::workers()` / `worker_samples()`; CLI JSON field pending CLI lane | n/a | n/a | `[partial]` |
| OTel counter / gauge / histogram (in-memory) | Core `OtelSink` + `wang-otel` library classes | No | No | `[partial]` |
| OTel span start/end/attributes | Core `OtelSink` + `wang-otel` `Tracer`/`Span` | No | No | `[partial]` |
| OTLP/JSON serialization | Yes, shape matches `wang-otel::otlp_json` (`resource` / `metrics[]` / `spans[]`) | n/a | n/a | `[implemented]` (serialization only) |
| OTLP collector network export | Not implemented; `export_http` records endpoint + `status: "partial"`, opens no socket | n/a | n/a | `[planned]` |
| AOT function instrumentation | Interface/entry-point design only; code owned by the AOT lane | Not implemented | n/a | `[denied-by-ownership]` |
| Allocation call stacks / line-level profiling | Not implemented anywhere | Not implemented | Not implemented | `[planned]` |

## pprof cross-worker aggregation

The interpreter runs coroutines on a fixed pool of OS worker threads. The
profiler sink is process-level: the entry VM activates a shared sink when
profiling is enabled, and every worker VM records into the same aggregated
state. Samples are tagged `main` or `worker-<index>`, so frames started by
`wang func` / `task.launch` are no longer lost to per-VM isolation.

- Reported entries merge all tags: call counts and inclusive time are summed
  across the main VM and workers.
- The JSON document keeps the `wang-pprof/1` format: `format`, `elapsed_ms`,
  `samples`, `functions[]` (`name`, `calls`, `total_ms`, `avg_us`).
- The per-worker breakdown is available on the core `Profiler` handle
  (`workers()`, `worker_samples()`); emitting a top-level `workers` object in
  the CLI JSON is tracked under the CLI lane.

### Sample

Four `wang func worker(...)` jobs each call `compute(...)`:

```json
{
  "elapsed_ms": 12.26,
  "format": "wang-pprof/1",
  "functions": [
    { "name": "m0::worker", "calls": 4, "total_ms": 37.03, "avg_us": 9257.85 },
    { "name": "m0::compute", "calls": 4, "total_ms": 36.36, "avg_us": 9090.53 },
    { "name": "m0::main", "calls": 1, "total_ms": 0.51, "avg_us": 506.60 }
  ],
  "samples": 9
}
```

`samples = 4 worker + 4 compute + 1 main`, matching the four concurrent
jobs.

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
`otlp_json`, and the `[partial]` `export_http`. The core sink mirrors the same
JSON schema so a future builtin bridge can forward interpreter events into
the library model without a format translation layer.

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

    io.println(otel.otlp_json(m.collect(), t.collect_spans()));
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
- The OTel sink is in-memory only. No exporter, collector connection,
  batching, retry, or TLS exists yet.
- AOT binaries carry no profiling or telemetry instrumentation today. The
  planned insertion points (entry/exit trampoline, shared sink symbol) are
  recorded in the lane report; the AOT lane owns that implementation.
- Wasm skips the native scheduler and the shared sink aggregation.

## Related

- [`pprof.md`](pprof.md) — `wang pprof` usage and sampling semantics
- [`runtime-analysis`](../openspec/specs/runtime-analysis/spec.md) — `wang analysis` heap/stack snapshots
- [`libraries.md`](libraries.md) — official library list (`wang-otel`, `wang-prometheus`)
