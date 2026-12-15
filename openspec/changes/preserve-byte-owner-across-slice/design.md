## Context

The VM copies the validated half-open range into a new vector (`builtins.rs`, byte method `Slice`). Win64 lowers the same built-in to byte op 4; `bytes_runtime.inc` calls `t_wstr_new` for a new header and copied payload. Neither is the sharing `View` or `Sub` operation. The mandatory ownership walk used to treat the copying receiver as an escaping call operand.

## Decisions

- Recognize only a resolved built-in Slice over a live, still-fresh lexical byte[] identifier with local resolution, exactly two checked int32 operands and byte[] result. All other calls keep their existing operand walk.
- Inspect the receiver without transferring it. Walk both bounds once in evaluation order using the same mutable flow state. Never restore a prior bit: a bound can publish the receiver or a different owner. A receiver lacking proof takes the ordinary path, also visiting both bounds.
- Do not classify the result as a new trusted origin. Existing window authorization, control-flow joins, loop fixed points, async checks and the declaration, source and exact cached-site proof for growth remain required.
- Only `ownership/take.rs` changes in production. VM and native evaluation, range errors, allocation, archive schema, syntax, host ABI and editor grammar do not change.

## Limits

This is a copying operation, not a new zero-copy loan. It grants no general reclamation of alias lifetimes or authority for raw views, unknown callees, or copies. Reverting this checker rule restores the previous conservative refusal.
