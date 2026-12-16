## Why

One-shot JSON analysis handles a Wang runtime error in main but returns early without any report when a checked global initializer fails during cold loading.

## What Changes

Publish the existing terminal analysis snapshot for a checked cold initializer runtime failure, including the normally captured output and completed function profile. The JSON execution still returns a nonzero status and never invokes main.

## Capabilities

### Modified Capabilities

- `runtime-analysis`: report initialization runtime failures through the existing one-shot JSON contract.

## Impact

No JSON schema change, new server, new instrumentation, or changes to compile and VM preflight rejection.
