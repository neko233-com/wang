## Why

After a fetch, a local branch or the current checkout can still be older than the selected remote tip. An explicit update can therefore report success yet leave a warm machine on a different revision from a cold machine.

## What Changes

- Validate the selected ref and use the commit from an exact one-ref fetch, including annotated tags and the remote default.
- Reject a moved locked tag before checkout. Check the detached HEAD and carry its verified commit into lock generation.
- Keep ordinary offline pin reuse, path overrides and the v1 lock format unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `package-registry-git`: R8 explicit updates of a direct Git dependency.

## Impact

Affects the Wang package resolver, CLI integration test and package documentation. No new transport, public flag, external service or dependency.
