## Why

A strong-reference clone passed inline to a Wang call inside Result.Try survives indefinitely in native code, even though the same evaluation drops it in VM. Existing lexical cleanup only covers named local handles.

## What Changes

- Give existing Result.Try a narrow checked temporary-argument proof for direct scalar observer calls with integer Rc/Arc inputs.
- Release the one owned argument after the proved borrowing call and before the Ok/Err edge. Reject uncertain inline temporary borrowing with a binding-first diagnostic.

## Capabilities

### Modified Capabilities

- `ownership-memory`: checked Result propagation can release proved strong-reference argument temporaries on normal and early-return paths.

## Impact

Applies only to an outer direct Result.Try operand call with an owning inline strong reference. It does not change ordinary named borrowing, object retention, task, dynamic ABI, or general cleanup semantics.
