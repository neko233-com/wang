## Why

The old erased-generic path gives an unconstrained identity call a generic
result. Windows native cannot directly print that result, even when the VM
prints both inferred float64 and bool correctly. Coercing a value through
the erased ABI is different from compiling a concrete function body.

## What changes

Offer explicit, closed scalar specialization for one type parameter.
Both backends call one checked concrete instance, built with the existing
checker and statement IR. Bound clone creation, reject unsupported syntax
and entry points, and keep synthetic names out of source symbol identities.

## Impact

Adds an opt-in annotation only. Unmarked generic definitions retain their
existing erased behavior. No new runtime object format, external ABI, parser
syntax, generic collection layout, or native fallback path.
