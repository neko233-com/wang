## Why

The explicit local PackedList<float32> can already loan a read-only window. A game-side update of a bounded range must currently manipulate the whole owner. Admit an exclusive writable window to express and enforce which existing lanes it may update without exposing storage.

## What changes

- Add the source-only local spelling `let part: PackedWrite<float32> = owner.WriteSpan(start, count);`.
- Share the loan identity, operation rules and checked operands across the checker, VM and Win64 lowering. During a write window all owner aliases are unavailable; preserve the old read-window rules.
- Add one normal bounded consumer and check-only cases. No raw view, owner growth through a span, ABI, parser, C/runtime object, ordinary List or cross-platform change.

## Affected specification

`foundation`: bounded exclusive lexical write windows over packed binary32.
