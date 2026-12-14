## Why

A checked `Task.LaunchFallible` worker can already call the three core assertions. On failure the VM logs an ordinary task error but can report a successful Join; a default Cranelift executable can exit the whole process. Both disagree with the existing scoped return and cleanup contract.

## What Changes

- Lower resolved `Assert`, `AssertEq`, and `AssertNe` calls to one checked assertion instruction that describes operands, failure condition and terminal reason.
- Use it in the VM, Cranelift and the scoped failure proof. A failed assertion in an opted-in checked worker uses the existing cleanup/failed return edge, without ending the process or cancelling siblings.
- Keep ordinary assertions and native test reporting, existing comparison scope, and resumable assertion rejection unchanged.

## Capabilities

### Modified Capabilities

- `coroutines`: add the scoped checked assertion return edge.

## Impact

Core checked Call plan, failure proof, VM/AOT lowering, language reference and executable regressions; no scheduler ABI or C runtime changes.
