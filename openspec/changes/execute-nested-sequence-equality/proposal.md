## Why

Checked concrete scalar sequences already have shared equality, but a nested sequence fell through to native pointer identity. Distinct nested arrays and lists with the same contents therefore compared differently in the VM and the default Cranelift PE.

## What Changes

- Extend the one typed equality plan along exact concrete array/list element paths.
- Reuse per-level alias, length and ordered element semantics and the VM's existing depth cutoff.
- Refuse exact concrete native comparisons with unsupported leaves rather than silently compare addresses. VM dynamic comparison and top-level erased/read-only values are not redesigned.

## Capabilities

### Modified Capabilities

- `foundation`: Extend the checked sequence equality contract from one scalar level to exact nested shapes.

## Impact

Shared core comparison plan, VM comparison dispatch, Cranelift expression lowering, tests and reference text. No C runtime, ABI, AST, checker, CLI schema or editor syntax changes.
