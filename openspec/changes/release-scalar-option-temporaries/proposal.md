## Why

The checked ordinary-call lifetime proof recognizes a scalar or scalar Result, but not an equally non-owning Option constructed from a scalar observation. Native lowering then receives no fresh argument positions, even though the VM drops its temporary argument vector on return. A weak observer can see a retained clone after either return arm.

## What Changes

- Prove direct scalar Option constructors on every executable return of a non-retaining observer.
- Reuse the existing per-position cleanup stack for proved integer Rc/Arc temporaries.
- Cover argument lifetime, empty and zero tags, wide payloads, borrowed companions and rejected proof shapes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: ordinary temporary arguments of proved scalar Option observers.

## Impact

Only the shared checked IR proof, its fixtures, and ownership documentation change. No new syntax, ABI, runtime object, VM or native lowering, or expansion of Result.Try.
