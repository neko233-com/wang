## Why

The virtual path helper validates one lexical resource key. Asset and package manifests also need to reject keys that normalize to the same file or make one file an ancestor of another before exposing any index.

## What Changes

- Add a Wang-owned bounded index of relative file declarations under one common normalized base.
- Report the first bad member and its first conflicting input ordinal when applicable.
- Keep existing lexical rules and package imports unchanged.

## Capabilities

### New Capabilities

- **virtual-file-manifest**: Bounded lexical file manifest indexing.

### Modified Capabilities

None.

## Impact

Adds one opt-in API and its tests to the existing fs package. It performs no filesystem I/O or change to host authorization.
