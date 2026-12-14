## Why

Source watch can miss a repaired edit if the checker or parser reads different bytes from the pre-check poll, then an editor restores the poll value. A newly reached local dependency can also change its entry after its manifest was parsed but before a snapshot is recorded. Either race can leave a running program stale with no later retry.

## What Changes

- Baseline failed attempts against the source bytes they actually observed, ahead of a previously sampled fingerprint.
- Use the exact TOML parsed for resolved path dependencies after a successful load, including a subsequent checker rejection or exact checked hit.
- Keep the existing boundaries on failed loader observations and semantic cache eligibility.

## Capabilities

### Modified Capabilities
- `hot-reload-modules`: freshness of source-watch retries and path manifest inputs.

## Impact

Core source watch only. No CLI flags, VM migration changes, new dependency resolution, archive changes or native cache identity changes. No root manifest, Git cache or failed foreign package coverage expansion.
