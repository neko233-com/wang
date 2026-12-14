## Context

The [four-lane contract](../../../docs/ordinary-async-two-child-proposal.md)
defines the entry signatures, 18-word read-only view, 13-word scratch
buffer, frame and slot ownership, negative leaf PCs and expected outputs.
This proposal targets the private S2 baseline `01eca2b` and does not unseal
any default path.

## Goals / Non-Goals

Prove exactly PC0 → PC1 → PC2 → Stop for the same owner. The first
projection and normal synchronous computation may feed the next argument
or create retained scalars. A producer is not an ordinary synchronous call.
No loops, launch inside a branch, extra task alias, transferred result or
implicit cancellation recovery is inferred from the control shape.

## Decisions

- Walk root bindings and their use sites in lexical order. For these
  dominating definitions, union each read over cuts between definition
  and use. Nested scopes do not leak. An argument is a predecessor read.
  Reserve 10 physical scalar slots plus the two private delivery words.
- Recompute source and cached plans independently. Preserve both call IDs
  even for the same resolved producer, both ordered site spans and the
  failure closure, including match operands and helper effects. The first
  descriptor cannot attest a stale second invocation.
- Close delivery once, without physically dropping the old observer. Issue
  a separate next-child request only after the first match and normal
  synchronous exit. Recheck external cancellation and active generation at
  commit. Aggregate child outcomes only for final publication after drain.
- Code ownership: front end owns checked IR, checker, scoped_failure and
  shared sources. VM owns interpretation, scheduler and registration.
  Win64 codegen owns the new v1 calls and thunks; C owns admission,
  registered leases, scratch validation, pin retirement and cleanup.

## Risks / Trade-offs

The new symbols must resolve against a matching private runtime before
execution. The two sites cannot use the single-child calling convention.
An old source reader must reject the unsupported shape on recheck. No
runtime layouts, keys or tickets are serialized. If that boundary changes,
version the format first. No public schema changes here.

## Migration Plan

Integrate all lanes only in the private opt-in build. Recheck real source,
an independently opened valid package and the matched Win64 image. Reject
old objects at link time, not by executing them. Revert the compiler,
runtime and private artifacts together to S2 if any gate fails.
