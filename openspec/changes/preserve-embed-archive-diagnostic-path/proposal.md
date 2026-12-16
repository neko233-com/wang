## Why

Cold and hot Embed archive admission flatten checked member diagnostics into text before the ABI callback. A diagnostic can display an archived member in its message while the callback's structured path is empty.

## What Changes

Preserve checked archive diagnostics until the Embed engine reports them. The checked member's actual path is returned through the existing path field. Envelope, target, or other archive failures with no checked source keep an empty path.

## Capabilities

### Modified Capabilities

- `embed-value-handles`: keep checked archive source paths and the existing atomic rejection behavior.

## Impact

No archive-format, C ABI layout, status, capability-policy, report-count, initialization, or legacy archive text change.
