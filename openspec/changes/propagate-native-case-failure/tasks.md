## 1. Runtime and lowering

- [x] 1.1 Start the case before global initialization, preserve the first cause and skip the body on setup failure.
- [x] 1.2 Propagate failures through synchronous native calls, checked operations and query callbacks with scoped cleanup.
- [x] 1.3 Regenerate the checked-in Windows x64 runtime from source.

## 2. Focused Windows verification

- [x] 2.1 Compare intentional failures, skipped effects, initializer errors and same-file recovery with the VM.
- [x] 2.2 Prove rejected SIMD stores are unreachable, initialized owners are released and normal code does not import polling.
- [x] 2.3 Bound owned Windows test processes and run the targeted CLI groups. Record evidence and remaining boundaries.
