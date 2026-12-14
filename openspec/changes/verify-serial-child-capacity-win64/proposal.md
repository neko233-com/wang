## Why

The VM has a real second-child capacity test. The private Win64 image has
not yet proved the corresponding linked rejection without synthetic counters.

## What Changes

Add one isolated C probe using the existing runtime and real waiting tickets.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: require a real Win64 capacity receipt for this private case.

## Impact

Test source and evidence instructions only. No runtime, ABI, linker,
shipped object, default build or public-language change.
