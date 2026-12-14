## Why

The checker resolves callable targets, but VM, Cranelift, and native reachability independently decipher invocation operands. The documented restriction on detached worker targets also needs the same check in both execution paths.

## What Changes

- Both backends consume the same resolved call/operand plan for direct, extension, class, interface, builtin, and SIMD calls.
- A detached `wang func` call rejects externs, builtins, and methods at check time. Its arguments are evaluated in source order in the caller.
- Preserve float, bool and unsigned scalar values when marshalling task arguments. No new scheduler, slot format, or syntax.

## Impact

W2 owns shared IR, checker integration, VM and Cranelift. AOT runtime C ABI remains unchanged. Value/handle ownership and asynchronous failure propagation are out of scope.
