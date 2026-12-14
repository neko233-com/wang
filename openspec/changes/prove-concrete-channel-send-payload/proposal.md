## Why

The erased generic parameter type is assignable to a concrete bool today. Passing integer 7 to a generic helper that sends its argument to Channel<bool> checked successfully, but a typed ReceiveOr printed 7 on VM and true on default Cranelift PE.

## What Changes

Reject unresolved payload coercion when checking concrete channel sends, and reject a destination whose generic identity has already been erased. Keep literal/container context and explicitly erased Channel<any>. No new receive operation or runtime change.

## Capabilities

### Modified Capabilities
- `coroutines`: checked provenance for channel writes.

## Impact

The checked Send/SendBlocking/TrySend operand, docs, source/archived checks, and backend regression fixtures. The underlying queue, external ABI and return values of existing receive operations do not change.
