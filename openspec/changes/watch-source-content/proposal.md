## Why

NTFS edits that keep their old modification time and size never reach the syntax cache. Reading a baseline after compilation can also acknowledge source bytes the compiler never checked.

## What Changes

- Poll discovered source-watch inputs by streaming content digest. Compare subsequent source with the exact checked bytes.
- Preserve earlier observations of watched configuration inputs and expose an opt-in per-attempt syntax trace.
- Keep archive watch, VM hot state/policy installation, and one-shot/native compilation unchanged.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: correct source-watch invalidation and describe actual proof boundaries.

## Impact

Wang CLI source watch, core build metadata consumed by it, scope-matched tests and documentation.
