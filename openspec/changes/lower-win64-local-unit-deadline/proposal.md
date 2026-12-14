## Why

A locally produced timer is not a captured root timer. It must be scheduled once from the activation worker, stay linked while parked and deliver its real terminal to a nominal match. A refused activation can be Failed without ever reaching its signal send.

## What Changes

- Reuse the proven DeadlineStart prologue, one signed duration action and existing timer child slot for the direct root activation.
- Bind the checked Unit continuation and release controls without changing legacy Boolean waits.
- Guard the three private receipts after Join, rejecting a missing effect rather than blocking or inventing a value.

## Capabilities

### Modified Capabilities

- `async-await`: one scoped-to-the-activation timer in a checked root-started Win64 Unit worker.

## Impact

Private compiler admission and native scheduler dispatch only. No new API, ABI field, thread pool, timer service, shared channel behavior, scoped callback permit or default activation. E3 is deliberately separate.
