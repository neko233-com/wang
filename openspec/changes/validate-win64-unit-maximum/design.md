## Context

A single wait with a channel or Arc and the eight waits of the sequence-limit case share `0x10000`. Both select capture zero. The latter has no second capture.

## Goals / Non-Goals

Authenticate one checked Task, eight distinct wait sites, seven forward edges and ordinary scalar transport. No arbitrary graph, loop, owner slots, new thread service or alternate start.

## Decisions

- The checker verifies all sites, source bindings and spill lifetimes. The native compiler also checks slot zero, adjacent PC edges, the previous epoch's outgoing mask, scalar-only spills, targets `0x10000` and edges `0x0080402010080402`. The private width code 3 at bits 41–42 is selected without subtracting two from one.
- Require the exact tuple in the runtime, no owner bit, a registered target and three zero unused words. Strip the width code before dispatch; retain the Unit marker, sites, selectors and edges. The other Unit routes still require codes 0–2 and a second handle. Ordinary Join, child and deadline routes keep their controls.
- The target is stable once terminal, so only PC1 can actually park. Reuse one existing ticket and the existing release path. No body receives control 2; 3/4/5 never occupy any spill lane. The worker lease test counts active steps separately from sleeping observers.

## Risks / Trade-offs

This is a local compiler and embedded runtime pair. Revert the pair together. The C probe directly exercises the scheduler but substitutes the callback and cannot certify generated code.

## Ownership

Native lane: `crates/wang-aot/src/{runtime.c,typed_unit.rs}`, `crates/wang-aot/tests/fixtures/windows_unit_maximum.c`, this change. Checker owns the shared source and graph proof. Integration owns the runtime object, Cargo and real VM, cold archive and PE receipts.
