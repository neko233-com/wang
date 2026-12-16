## Why

The checked ownership walk follows direct function and concrete method calls, but omitted resolved interface calls. A source method reachable only through an interface could mutate a tracked read-only view argument without being checked for writes.

## What Changes

- Reach the source-owned methods declared in the checked nominal interface's matching implementation set.
- Preserve existing release behavior, ownership modes, roots, and checks for unrelated classes or interfaces.

## Impact

- Affected specs: language-core.
- Affected code: checked ownership reachability only.
