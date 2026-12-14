## Why

An ordinary archive includes source and package link paths, but does not prove the owning packages' stable identity. Trusting serialized IDs would let an archive claim an arbitrary lock.

## What Changes

Add opt-in descriptive source evidence and offline verification from the caller's authorized checked source and actual Git objects. Compare source and executable graph, then issue stable IDs from the verified local source only.

## Capabilities

### New Capabilities

- `archive-source-provenance`: independent source and lock matching for V1 Wang archives.

## Impact

The default ABI, runtime decoder, source and legacy symbol modes remain unchanged. No keys or signatures, archive deployment changes, mobile consumer support, or automatic trust.
