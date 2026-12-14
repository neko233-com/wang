## Decision

Use the resolved call, its exact Wang definition and executable Body. Number
operands in evaluation order, including extension receiver zero. Admit
concrete synchronous scalar observers of integer Rc/Arc parameters only.
The ordinary observer may read a formal via builtin Get or StrongCount,
combine scalars, branch, and return a scalar or a scalar Result. A checked
integer constructor and a checked local Clone each produce one caller-owned
position. Named locals are borrowed, never scheduled for cleanup here.
An opaque companion reference invalidates the whole proof. The compiler
never executes a prefix, follows a function by spelling, or trusts a cached
ownership list from a package. A missing ordinary proof grants no new drop.

Apply this as a separate policy from Result.Try. Its existing Get-only
restriction, direct function requirement, Result signature and error at the
unproved argument stay intact. Neither mode deduces ownership from the
return carrier alone. Exclude returned aliases and ownership transfers,
unknown forwarding, storage, captures, mutable borrows, annotations other
than an extension marker, type erasure and indirect dispatch.

## Native boundary

Reuse emit_direct_call and its cleanup stack. Each completed fresh operand
joins that stack immediately after evaluation, before later operands.
Nested calls release their own suffix only. After the call, pop this suffix
in reverse before continuing. Existing recoverable exit edges release the
initialized prefix instead; there is no second normal cleanup on that edge.
The standalone process panic remains non-returning. No new general unwind
mechanism, scoped-worker signature permission or ownership-return ABI.

## Verification scope

Inspect producer and drop identities in compiler IR, including the later
operand's recoverable exit. The Wang fixture tests ordering and weak-observer
deltas, not heap bytes. Constructor balance needs independent logical event
or corresponding instruction evidence. No RSS bound, cross-backend raw
StrongCount equality or claim about all callers.
