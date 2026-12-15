## Decision

A checked value record is not a class reference. For deterministic expression
results and return types, resolve the exact type key in the project's checked
declarations. Require a non-generic value with no interfaces and 1–4 flat
`int32` fields. Keep the previous parameter whitelist. Other effects retain
their previous rules for both positions.

The ordinary checker already checks completeness, uniqueness and immutable
fields. The effect pass additionally matches the constructor resolution and
every checked initializer to its declared field, then scans the initializer
even if the caller reads a different field. A direct field read requires the
checked owner and matching projection type; the scanner visits the entire
base expression. Global and enum resolutions retain their own paths. No
source spelling, annotation or display name proves a call safe.

## Casts and calls

Read the signed operand and result types and the pre-promotion `Code::Cast`
width. Admit only explicit int32 to int64 or int64 to int32 with matching
checked destination. A narrower intermediate re-widened by context is not
evidence for an int32 to int64 cast. Scan the whole operand as usual. This
preserves Wang's existing signed conversion rules; it does not prove that a
narrowing operation retains all bits.

Direct target bodies and arguments are verified transitively, including
calls reached through these new expression forms. No exception for MINSTD,
no mutable field, method, global, dynamic dispatch, external entropy or
record parameter is added. A language-level determinism proof about normal
completion does not assert allocation, panic, progress, task ordering or
cross-platform behavior.

## Implementation scope

The compiler change is confined to `crates/wang-core/src/effects.rs`; its
static controls use `crates/wang-core/tests/effect_contracts.rs`. The only
library change is a declaration annotation in `stdlib/minstd.wang`. The
consumer imports that module without copying its algorithm. Reverting both
the proof and annotation together restores the old conservative boundary.
