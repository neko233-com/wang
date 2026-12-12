## Why

The Demo3D project fails strict Clang compilation: w_field returns an object handle by value but the checked setter requires a non-const lvalue reference.

## What Changes

Accept a const reference to the shared handle. Only the pointee is modified.

## Impact

Embedded wang2cpp header only; no new syntax, no readonly or public ABI change. Rebuild Wang CLI before generating game hosts.
