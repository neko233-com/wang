## Why

WNGR1 correctly rejects unknown IDs but accepts any recognized scalar tag for an untyped retired ID. An older bool field can be relabelled as int8 with an unchanged length and still imported. The declaration has no way to encode that field's former wire type.

## What Changes

- Allow an explicit portable record tombstone to pin its former wire type.
- Use the same immutable WNGR1 scalar tags for declarations, old reader and current writer.
- Check a pin against the prior released declaration and reject weakening it in later releases.
- Keep untyped legacy declarations, hot-only rules, bytes, old archives and published C ABI unchanged.

## Capabilities

### Modified Capabilities

- `portable-records`: pin the known scalar type of a retired numeric ID and enforce it before accepting old data.

## Impact

Own only core records and annotation semantics, their focused tests, and portable-records docs/specs. This is not a migration registry, authentication, native object-layout change, parser or editor-grammar change.
