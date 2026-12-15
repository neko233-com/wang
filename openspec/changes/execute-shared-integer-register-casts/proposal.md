## Why

Ordinary integer casts already have the same truncation and signedness semantics in
the structured VM and Win64 backends. A scalar function that uses one currently
falls back from the verified register graph, even in the absence of calls or loops.

## What Changes

Represent one explicit cast between checked primitive signed or unsigned integer
registers in the existing graph. Verify initialization and type identity once and
execute the register operation in the VM and ordinary self-linked Win64 lowering.
Preserve the original conversion width even when the enclosing computation returns
a larger type. Keep behavior outside the proved slice on the existing path.

## Impact

- Affected spec: `foundation`.
- Affected code: checked register lowering and verification, VM register execution,
  and ordinary Win64 register-graph execution.
- No public syntax, ABI, archive, hosted/runtime, ownership, or cancellation change.
