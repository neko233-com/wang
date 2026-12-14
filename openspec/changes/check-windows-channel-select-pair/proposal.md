## Why

Channel.Select previously passed ordinary checking, but no Cranelift lowering existed. Even a checked Task.LaunchFallible waiter could remain blocked after cancellation and then publish an apparent ready index when another thread forced a channel wake.

## What Changes

- Check a fixed pair of homogeneous integer channels in the existing call spelling.
- Share coherent, non-consuming selection and cancellation delivery between the Windows VM and default self-linked PE.
- Close the erased/dynamic fallback, leave general select and resumable I/O unsupported, and safely refuse blocking in a task without a checked return/cleanup path.

## Capabilities

### Modified Capabilities

- coroutines: synchronous bounded two-channel selection under a verified task scope.

## Impact

Windows x64 MSVC VM and in-tree PE only, no hosted/plug-in/hot or cross-target claim. Existing repository use of a named pair is migrated to an equivalent literal pair; old arbitrary-array/erased calls are deliberately rejected.
