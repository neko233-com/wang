## Why

A worker currently looks up the latest process-wide profiler when it returns, not the profile of the VM that admitted it. An independent run can steal the sample or gain samples from a VM that never enabled profiling.

## What Changes

- Bind the optional profile to each admitted interpreter job and propagate it to descendants.
- Keep the recorder and tag selected at function entry until the sample is committed.
- Preserve the explicit low-level profiler API, the CLI `wang-pprof/1` schema, and the existing invocation counters.

## Impact

- Affected spec: `profiler`.
- No scheduler ownership, program execution, new measurements, native, or OTel changes.
