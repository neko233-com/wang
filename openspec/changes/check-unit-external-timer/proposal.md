## Why

A single captured Task can be an external timer, an ordinary job, or a leaf of a nested activation. Their frame layouts coincide. A successful checker must not make arbitrary Task captures admissible just because a timer uses one slot, or let a Boolean Join hide the cause of a range rejection.

## What Changes

- Link each direct Unit start to one immutable timer producer and its use in a straight-line local window of main.
- Authenticate the actual checked terminal match, failure helper, timer metadata and the final discarded Ready observer.
- Require execution to check the actual timer identity at the corresponding once-only start. Keep the original sources as controls.

## Capabilities

### Modified Capabilities

- `async-await`: checked direct observation of an externally created timer in the isolated typed dialect.

## Impact

No new public launcher, implicit wait, frame layout or archive encoding. No support for a deadline created inside the async worker. Shared runtime validation and actual Windows evidence are separate gates.
