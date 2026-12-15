## Why

The archive writer allocates `deps/pkgN/` folders by first use, reserving real local folders first. A path-only hot lookup can mistake a different package's identically named declaration for the old one after a benign import reorder.

## What Changes

- Compare checked package links and byte-identical relative file trees at the existing VM preflight. Use one lookup for globals, marked schemas and nominal owners.
- Reject a lost or ambiguous owner when retained state depends on it. Keep unchanged ordinary module paths and entry-role matching.
- No archive format, package resolver, authorization policy, persistent ID or origin attestation change. No new support for migrating changed dependencies and renumbering them in one step.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hot-reload-modules`: preserve verified package ownership across archive folder moves.

## Impact

`wang-core` keeps one internal collision flag on checked modules. The VM compares two in-memory checked projects, without opening files or inspecting optional provenance. Affected ambiguous swaps require a separate compatible update or cold load.
