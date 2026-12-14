## Context

A consumer has int32 and optionally Channel<int32> captures, a scalar
preparation region, a fresh direct child, one exact await and an exhaustive
three-case projection. PC1 has no successor. S1 rejected every PC0 local
read after suspension; this opt-in delta replaces that single rule, not the
requirements for ownership, calls or terminal coverage.

## Goals / Non-Goals

Retain precisely the immutable int32/bool locals used by PC1. Do not retain
owner types, handles, expression temporaries or unreferenced declarations.
No mutation, writeback, second await, alternate launch or implicit channel
transfer is added. Parameters retain their existing capture representation.

## Decisions

- Resolve locals in lexical evaluation order using distinct identities for
  parameters, prefix definitions (ordinal and initializer ExprId), nominal
  Ready payloads, and resumed bindings. Settle scalar literals before layout.
  A binding sees its outer environment while evaluating its initializer.
  A branch receives a copy of the enclosing environment. Current payload
  shadowing errors remain errors.
- Only read edges from the resumed region to a prefix definition select
  storage. Do not recursively retain the operands of a retained initializer.
  Walk the union of the three result expressions, helper arguments,
  conditions, effect operands and nested branches. A helper parameter never
  aliases a caller definition. Deduplicate by definition, not by use count.
- Store selected ordinals in ascending order. ChildLive and the corresponding
  ordinary scalar Spill must agree on binding and type. The root spill is
  immutable. The incoming and outgoing masks both describe the same low n
  bits, matching Stop metadata; no mask travels to a successor. New spill
  and writeback masks remain zero. No packed target or graph change.
- Keep ordered use-to-definition evidence in the checked trace. Recompute
  it from the source and cached IR, not from a persisted descriptor. In a
  fresh source archive read, rebuild it even when entry, version and
  package name are identical. Do not patch a header or trust a previous
  in-memory proof for another load.
- The VM and Win64 lanes separately consume this layout. They must stage
  no partial publication on failure, preserve the two result words, restore
  at PC1 only, and release the frame once on success, cancellation or error.

## Risks / Trade-offs

Path-insensitive union may reserve slots for branches not taken in a given
invocation; this avoids per-terminal layouts. The eleventh distinct read,
not the eleventh declaration, gets the diagnostic span. Runtime storage and
cleanup have to pass independently of checker acceptance.

## Migration Plan

The focused Windows checker group is
`cargo test --locked --offline -j2 -p wang-core --test checked_async_child`
on the isolated typed compiler; the S2 cases use filter
`structured_child_live_`. These are reproduction instructions, not release
evidence. Use the two frozen examples and the existing S1 zero-slot control.
The mixed input at 4 expects Ready 60 and observed child cancellation 16;
input 1 expects child failure and -20 without losing aggregate failure.
The sparse input at 4 expects 44. The eleventh-use mutant is a diagnostic
only; never run it. Roll back all private S2 lanes together to the S1 seal.
Keep the flag off in production and do not alter the public ABI.
