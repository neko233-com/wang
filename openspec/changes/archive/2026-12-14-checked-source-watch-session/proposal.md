## Why

Source watch parses unchanged files from its syntax cache but repeats all semantic checking on manifest-only edits that leave every checked input unchanged.

## What Changes

- Reuse one still-live checked program inside a source-watch session after fresh dependency resolution and authorization prove identical ordered inputs.
- Keep whole-program type checking for changed inputs and the existing VM publication policy; do not add a daemon, artifact cache or per-module type-checking claim.
- Emit opt-in semantic reuse counters alongside existing watch syntax telemetry.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: R3 specifies when filesystem source watch can reuse the previous checked result.

## Impact

Wang source-watch loader, driver, CLI/watch tests and the matching documentation only. No native linking, archives, editor protocol or credential changes.
