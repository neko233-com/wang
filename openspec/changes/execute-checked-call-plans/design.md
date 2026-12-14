## Context

A checked call already has a resolved target identity and checked expression IDs. Invocation needs an explicit representation of which receiver, if any, is evaluated. Imported qualifier names and SIMD immediate lanes are not runtime operands.

## Decisions

- Project a borrowed call instruction from the checker resolution plus checked expression tree, as with existing compute instructions. One plan identifies the target and ordered operands; it does not resolve symbol names itself, clone source trees, or introduce an execution backend.
- Native reachability follows the same receiver/argument list. Interfaces continue to retain implementations by their checked interface key.
- Reuse the call plan's detached-target check at check, VM, and Cranelift points. Keep existing externally callable normal functions. Existing native task slots encode scalar values in i64 with f64 bits and I8 booleans normalized; VM copies unsigned scalars without converting their kind.

## Boundaries

No change to call ABI, package permissions, object retention policy, or scheduler lifecycle. General expression storage and exception cleanup are still separate.
