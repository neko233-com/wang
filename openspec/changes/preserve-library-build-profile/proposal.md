## Why

The CLI validates a selected profile for `build --mode lib` but then checks the archive's source using the default policy. A checked refusal can become a published archive, or an explicitly permitted build can fail.

## What Changes

- Pass the already selected module profile into the existing library compiler just as other build modes do.
- Keep the standalone `build-lib` command and builds without an explicit profile on the default policy.
- Check both the produced policy snapshot and the absence of newly published outputs on rejection.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `build-profiles`: library packaging must honor the selected module profile.

## Impact

Only CLI library build dispatch, in-process CLI regression tests, the build-profiles contract and package documentation. No changes to the archive format, loader, ABI, provenance commands or native backend.
