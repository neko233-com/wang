## Why

Native code consumes the VM's verified forward scalar graph, but a direct call currently forces the entire caller back to the structured native lowering. The bytecode already records the checked target, the evaluated operand registers and the scalar result kind.

## What Changes

- Consume eligible same-module native calls from the verified graph rather than rewalking the caller's operand expressions.
- Keep original native ABI and ordinary target bodies, including those that need the structured emitter.
- Preserve the existing synchronous case failure branch before binding a native test call result.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: Shared checked scalar graph calls and their original native status edge.

## Impact

Only the default plugin-free Win64 self-link backend changes. No VM, runtime, ABI, archive, symbol export or caching changes.
