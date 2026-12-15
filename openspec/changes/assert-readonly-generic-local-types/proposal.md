## Why

Explicit constructor tuples establish exact readonly generic identity, but an already-checked reference cannot name that same type at an ordinary local binding. Code that groups cells qualified by module should be able to state which product it holds while keeping the existing owner and call paths.

## What Changes

- Allow readonly local annotations in ordinary synchronous free functions for already-checked readonly generic references.
- Require the qualified declaration and exact ordered argument tuple, including a checked scalar-only child reference at the existing one level.
- Check the initializer without context and preserve its reference and instance identity.

## Impact

- Affected spec: type-system-generics.
- No signature, mutable annotated local, generic annotation elsewhere, runtime or archive ABI change.
