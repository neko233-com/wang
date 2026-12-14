## Why

Offline preparation with `wang get` may accept a child lock that `wang check` rejects, and a path-only graph may create or overwrite a root file without any Git pin to record.

## What Changes

- Validate the selected local package's lock before reporting resolution success.
- Leave the root lock absent or byte-identical when the resolved graph has no effective Git edge.

## Capabilities

### Modified Capabilities

- `package-registry-git`: make ordinary path-only `get` agree with lock validation and the existing no-write rule.

## Impact

Package resolution bookkeeping and targeted Windows CLI regression. No lock migration, Git policy, package identity, archive or cache change.
