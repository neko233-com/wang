## Why

The default Windows PE scheduler collapsed all unsuccessful Join observations to false when a continuation was claimed. This lost the difference between target cancellation, target failure and a rejected dependency before the consumer ran.

## What Changes

- Keep the exact cause on the current freestanding ready ticket until the generated Join callback. Convert only Completed to true, without changing callback arguments.
- Exercise both registration orders, final child drain, failure precedence, cycle rejection, waiter cancellation, duplicate delivery and the deadline start boundary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: preserve target status through the default Win64 continuation queue, matching the VM's existing distinction.

## Impact

No new syntax, API, observer, public outcome, scheduler, blocking Join or worker. This is a prerequisite to typed results, not support for ordinary typed async.
