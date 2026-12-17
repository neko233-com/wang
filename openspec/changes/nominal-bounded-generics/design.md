## Design
The parser records each bound by declaration ordinal and retains its ordinary
TypeRef. The checker resolves one visible interface to its qualified key. Only
bare parameters of the declared slot and separate concrete scalar inputs/results
are admitted. A bounded body permits typed scalar expressions, immutable scalar
locals, conditional blocks and calls on exact original constrained parameters.
It checks symbolically with the interface, even if unused; a method not listed
by the declared interface cannot be supplied by an implementation or extension.

At each checked direct call, infer one concrete reference class from the slot
arguments. Every bound operand must have that exact nominal key and its checked
class must declare the exact interface key. Clone, renumber and recheck once per
ordered nominal instance. Carry forward only the interface-resolved call sites
of the same cloned body, then verify each concrete method identity, visibility
and scalar signature and emit the normal checked class method resolution. The
common direct call machinery owns evaluation order and ABI adaptation; there is
no dictionary, interface boxing, dynamic name fallback or globally unique
persisted instance ID. The nominal part of the internal symbol is encoded
without namespace delimiters; the semantic type remains available in the
existing checked instance description. The shared 64-instance budget still
applies. ABI 2 stores source, not per-build IDs or specializations.

The stock filesystem run, native source and server pack preflights can check
ordinary code under their original hybrid executor and permission profile.
They opt into the ordinary bounded syntax only provisionally. When the
checker would otherwise succeed, the same typed-task predicate used for
dispatch rejects a checked typed root combined with a nominal bound using
`E_GENERIC_BOUND_TYPED_TASK`. This preserves earlier checker diagnostics and
leaves typed-only diagnostics unchanged. For newly mixed input, the refusal
can precede route-local checks performed after the checker returns, including
the archive source-shape and capability sealing checks. A bound cannot select
another profile or authorize a typed artifact. Host sources, typed archive
reopen and private role checks never take the stock allowance.

## Scope
This is not general constraints, explicit free-function type arguments,
recursive/forwarded bounded calls, inheritance, new ownership, erased dispatch,
an ABI extension, a task target or other platform sign-off.
