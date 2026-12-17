## Why

The Win64 native positional adapter can call checked mixed DLL exports,
but the ordinary VM has only exact zero/one-argument signatures. Add a
small, finite two-slot numeric boundary for the same source and cold ABI2
consumers without adding another loader or treating typed externs as raw
pointer calls.

## What changes

- Windows x64 MSVC VM accepts exactly two 32/64-bit integer or float
  arguments, in either order, and the same result types or void.
- Check the target-scoped signature, result, actual count and both actual
  values before resolving the export.
- Preserve the existing zero/one path, native lowering, provisional reload
  gate, provider, host callbacks and pointer contracts.

## Impact

Ordinary committed Windows x64 MSVC VM only. Two-argument pointer and small
integer shapes, three or more arguments, foreign aggregates, variadics,
other targets and new worker capabilities are outside this change.
