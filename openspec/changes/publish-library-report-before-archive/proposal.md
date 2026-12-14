## Why

The normal library CLI reported an archive write and replaced the watched image even when the mandatory pack report was locked. A failing build could therefore change a later hot load.

## What Changes

- Share one paired publication path between ordinary `build-lib` and `build --mode lib`.
- Stage and flush the archive beside its final path. Reserve and flush the required report before committing the archive by rename. Report success only after both steps.
- Restore the previous report or remove a newly created one on commit failure. Preserve the original error even if cleanup itself fails.

## Capabilities

### Modified Capabilities

- `build-profiles`: bind the R3 library commit point to the R4 report requirement.

## Impact

Windows release validation only. No new archive format, target, policy or runtime authority. Provenance, standalone core packing and non-library packagers keep their existing publication behavior.
