## Why

The continuation planner executes independent branch groups but previously rejects a branch inside one selected lexical arm. Nested suspension requires preserving only active lexical state and retiring it before the enclosing convergence.

## What Changes

- Add depth-two checked lexical region paths to the existing acyclic continuation graph.
- Allow only scalar spill slots to survive a suspension inside an arm, restoring shadowed bindings in their original scopes and clearing them before exiting that arm.
- Keep ordinary async, the existing scope ticket and cancellation, the native frame ABI and previously implemented sequential continuations unchanged.

## Capabilities

### Modified Capabilities

- async-await: checked nested continuations with lexical scalar state.

## Impact

Shared checked plan, VM/Cranelift resume-only restoration and focused Windows evidence. Dynamic await, loops, a third lexical level and owned spill transfer inside arms remain unproven.
