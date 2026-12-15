## Why

Reordering two imports can give the same enum a new project-local key, or
give its old key to a homonym. Neither result answers whether an existing
reference handle still has the same checked payload.

## What Changes

- Reuse the already paired module identities for a directly held ordinary
  enum. Compare the declaration name and all member names and codes.
- Retain the same allocation and weak observers without opening the payload.
  Keep existing checked equality for other payload shapes.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: invariant handle typing for direct ordinary enums.

## Impact

This is a VM migration check. There is no new syntax, ABI, serializable
identity, package rule, native plugin behavior or payload conversion.
