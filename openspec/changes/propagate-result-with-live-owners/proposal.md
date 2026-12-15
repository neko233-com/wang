## Why

Default Windows already handles scalar Result propagation and proved local strong replacement separately. It still rejects a plain synchronous function that combines them, even though the common return edge can clean the actual live slot.

## What changes

- Prove one immutable Result.Try binding outside a loop, with a leaf helper using only copied scalar parameters and the same scalar Result layout.
- Reuse the existing result and lexical return lowering. Neither the VM nor an object, runtime symbol, ABI or exported type changes.

## Capabilities

- ownership-memory: current local strong owners are dropped on the proved Err edge and normal Ok exit, including nested local owners.
