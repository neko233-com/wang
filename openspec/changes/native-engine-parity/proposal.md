## Why

BlackEngine's Windows native test gate reports 12 unsupported files despite runtime sources for FFI, logging and filesystem operations. Compiling the real Vulkan, logging and package workflows without VM substitution is necessary before performance claims.

## What Changes

- Connect the existing Ptr builtins and scalar indirect calls to Cranelift x64, with explicit errors and owner tracking.
- Wire supported native Log calls and filesystem existence / process dispatch used by the engine.
- Compare real interpreter and native output and require device/readback evidence for Vulkan.

## Capabilities

### Modified Capabilities
- `ffi-dllimport`: explicit native ptr support and error behavior
- `logging`: native log dispatch and wang2cpp routing/structured field parity
- `testing-runner`: avoid following filesystem test links during repeated directory gates
- `stdlib-fs`: AOT file presence and process parity
- `aot-wang2cpp`: correct native linker layout for large renderer modules

## Impact

Wang Cranelift compiler, freestanding runtime, tests and docs. No dependency on BlackEngine, no auto fallback and no changes to Wang syntax.
