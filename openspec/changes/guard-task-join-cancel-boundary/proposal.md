## Why

Cranelift can continue a cancelled worker after a task join returns its cancellation sentinel. The VM also needs an explicit delivery check when the target is already terminal.

## What Changes

Make task join and its existing await form cooperative cancellation delivery boundaries. A live waiter still gets false when the target was unsuccessful. This does not add a suspension state machine.
