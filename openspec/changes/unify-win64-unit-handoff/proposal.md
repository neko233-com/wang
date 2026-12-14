## Why

A scope parent can bind its one observation before Send and may retain an Arc while its child sleeps. This needs four captures plus a real cancellation token on one checked control-flow edge. The previous three-capture encoding reused a spare argument and cannot represent this safely.

## What Changes

- Share one private tagged context across inline and bound handoffs. Keep the four ordinary capture offsets; separate the token, role map, observation handle and release-only instruction.
- Authenticate both exclusive launch branches, the checked owner and exact bound observation use. Evaluate the token and child in source order once.
- Keep parent and child retains independent on allocation, dispatch, TLS failure, publication failure, cancellation and capacity refusal.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: certified native observer delivery with optional Arc and cancellation token.

## Impact

Gated Win64 only. No public layout, exported function, queue, host protocol, archive version or default change. This is the three-mode exercise_scope slice only; nested resumptions, siblings, ancestor rejection and root recovery are separate.
