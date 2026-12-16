## Why

The sealed Win64 typed root accepts direct literal capture and a narrow observable result but lacks two adjacent, statically identifiable forms: reading one immutable prelaunch scalar local and using the exact observed number as the program status.

## What Changes

- Admit one optional immutable Int32 literal local used as the exact launch capture.
- Permit the exact observed local as the native main's direct Int32 return.
- Keep the existing checked launch/await identity and retirement before success.

## Capabilities

### Modified Capabilities

- async-await: checked capture and observation shapes for the sealed Win64 typed root.

## Impact

Only the existing global-free, freestanding, no-plugin, self-linked Win64 x64 MSVC console route changes. No new targets, cache, pruning, generic Task surface, task ABI, multi-task path, or archive behavior. Actual focused verification is pending.
