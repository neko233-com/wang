## Checked shape and cleanup

Pair the immutable source initializer ID with ordinary executable Bind
lowering and the checked local type. For a copy, the current lexical
Variable must already be registered as an owned immutable Arena in the
active cleanup stack. Shadowing does not inherit another variable's
receipt. Only another certified Bind or a resolved Alloc, Len or End
receiver can directly read a copied owner; ordinary argument/result,
erasure, storage, weak copy and reassignment paths are not extended.

Stock self-linked Win64 code emits one internal retain operation on the
already-owned descriptor. The ordinary runtime rejects an empty, dead,
or count-exhausted frame owner before mutation. Successful retain
allocates nothing and shares End, metadata and current backing. Record
the acquired handle once in the same reverse-order cleanup stack, with
existing Arena release on fallthrough, loop transfer and return. End
does not consume strong-owner counts; final release detaches current
slot backing immediately even if a weak reference still keeps a
descriptor. No recoverable worker or native test failure path gains the
shape; fatal process errors are not lexical recovery.

The internal operation is in the existing Types input
`ownership_runtime.inc`. Rebuild and independently admit only the
matching source-marked Types object before executing the new code.
Keep the same runtime ownership export, no new allocator/import,
and do not use a stale Types object.
