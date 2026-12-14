## Why

The old list counts a comment as an await and no longer reflects the five migrated synchronous callers. A one-child prototype does not cover the expressions, scope trees and cancellation races used by the remaining continuations.

## What Changes

- Record the remaining source-to-worker edges and observations in [the cutover ledger](../../../docs/ordinary-async-cutover.md).
- Define one target async contract, ordering for migration, a default-switch gate, archive compatibility and rollback.
- Include a source-only inventory check for this baseline. Do not change active compiler behavior or enable an experiment.

## Capabilities

### Modified Capabilities

- `async-await`: proposed migration criteria, not a change to the currently shipped behavior.

## Impact

Documentation and offline audit only. No runtime fixture runs, production ABI assignments, CI or backend changes.
