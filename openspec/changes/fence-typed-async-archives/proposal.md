## Why

A source-only archive can be valid under two different async semantics.
An optional JSON extension would be ignored by existing readers. A cold
load or reload must never choose semantics from the source it receives.

## What Changes

- Reuse the mandatory archive ABI as the single compatibility fence. Default
  builds keep ABI 2. A private typed-async build writes and accepts only ABI 3.
- Prove that the matching reader reconstructs nominal TaskOutcome patterns
  and a checked child start; reject other versions before source parsing.
- No change to the normal compiler mode, user command line or launcher.

## Capabilities

### Modified Capabilities

- `wanglib-packaging`: distinguish the private typed producer from today's archive ABI.

## Impact

The change owns `wang-core/src/wanglib.rs`, a focused integration test and
one shared source fixture. It uses the checker owner's compile-time decision.
The archive is not a native executable or a migration format for live frames.
