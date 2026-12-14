## Why

Repeated checked native builds currently compile the same Cranelift object
even when all code-generation inputs are unchanged.

## What Changes

Add an opt-in Windows x64 MSVC self-link cache for Wang-generated objects,
not executables. Always rerun package resolution, semantic checking and linking.
Bind reuse to a freshly checked source graph, exact compiler image and active
policy/backend settings. Reject foreign or damaged storage and rebuild.

## Impact

Affected spec: build-profiles. Affected core: filesystem checker provenance
and package lock snapshots. Affected tools: Wang CLI and AOT. No change to
Wang syntax, editor protocols, VM, hosted runtime caching or default builds.
