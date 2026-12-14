## Why

The packaging specification still names a removed source exporter and lists an automatic backend that the current CLI rejects. Four pending standard-library checklists and two research notes can also send contributors down that obsolete path.

## What Changes

- Match the active packaging contract to strict Cranelift, explicit VM packaging and source archives.
- Keep the five outstanding standard-library checks open and point them to the Windows-first acceptance sequence.
- Distinguish historical selfhost observations from product requirements without erasing evidence.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `wanglib-packaging`: correct R2's entry points, backend choices and rejected combinations.

## Impact

Documentation only. No CLI, archive format, runtime, library behavior, install script, build script, workflow or release changes.
