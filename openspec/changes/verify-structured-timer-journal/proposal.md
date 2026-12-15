## Why

The existing structured-log sample selects only a file and disables rolling. Separate timer and ordinary logging tests do not show how coalesced events, a filtered dynamic level and the two console streams interact across two rollovers. This leaves the room journal without a byte-level Windows acceptance case.

## What Changes

- Add a standalone Wang consumer of the existing timer and heap packages and the built-in structured logger.
- Fix all clock inputs, check visible and filtered argument order, and specify an independent five-record oracle for two streams and three final files.
- Keep the two stream orders separate; only the journal itself gives a combined record order.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `logging`: make the supported Windows journal slice independently observable without extending the public API.

## Impact

Only the [fixture](../../../tests/fixtures/room-event-journal.wang), [guide](../../../docs/logging.md), [logging specification](../../specs/logging/spec.md) and this change. No timer, heap, logger, compiler, ABI or existing script change. No migration.
