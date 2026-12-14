## Context

Float division can produce NaN at runtime. Equality and relational ordering have intentionally different contracts. Signed native machine division traps at min/-1, but Wang specifies wraparound.

## Decisions

- Define guards and outcomes in checked numeric IR without depending on Cranelift enums or runtime value representation.
- Use the same integer division plan in constant folding, the VM, and Cranelift. Zero remains a fault, and the signed minimum/-1 pair uses a safe divisor returning the specified result.
- Evaluate float operands left to right before checking a relation. Ordered relations diagnose NaN; equality and inequality keep IEEE results.
- Standalone native diagnostics exit through the existing native fail hook. The native test runtime can return after recording a failure, so its lowering supplies a safe fallback without executing a trapping machine division. This leaves complete exception propagation and cleanup for later work; native float remainder remains explicitly unsupported.
