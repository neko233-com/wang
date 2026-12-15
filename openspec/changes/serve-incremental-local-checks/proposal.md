## Why

An editor can request a cold JSON check or keep a running program alive under
source watch. There is no persistent check-only route, and ordinary dependency
resolution can acquire or update a Git checkout. Neither behavior is appropriate
for an editor checking a fixed local tree on every save.

## What Changes

- Add an explicit, bounded JSON-lines transport for repeated local checks.
- Reuse checked source-watch state while excluding all Git acquisition before
  resolution. Keep the one-shot document and its diagnostic ordering.
- Measure real dependency edits, not a stream of unchanged requests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: bounded local checking with current authorization and locks.

## Impact

`wang-cli` owns the command and protocol. `wang-core` supplies a local-only
watch session. There is no new ABI, file format, cache directory or dependency.
