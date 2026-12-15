## Context

An erased native word does not prove that it is an object. The existing native class cast gate records concrete SSA results only after normal construction or checked reflected default construction. A target's source spelling is a lookup request, not its identity.

## Decisions

1. Use the VM's selector resolver and nominal comparison on the same checked tables. Exclude value types, templates and generated instances from this native subset. Reject unavailable evidence rather than returning false. No raw key is an accepted source selector.
2. On the already resolved builtin path, lower the first operand once, retaining initialization and the effects of every field expression. The second operand must be a pure literal. Only the existing constructor result map can supply an origin. The projection does not set a map entry or grant a cast. A branch or assertion can introduce a new block parameter. Preserve proven probes or typed references in a single straight-line region; a source variable name does not carry that proof across blocks.
3. Apply the ordinary builtin policy and check both declarations for pruning before emitting the answer. The query creates no dynamic table and does not count as one of the eight metadata operations.
4. A known nonmatch returns false. A proven match still requires a nonzero constructor result: the current runtime can return zero instead of an instance. This is not a dynamic type check, inspection of object memory, allocation recovery or a guarantee about individual backing slots.

## Limits and rollout

Use an ordinary local before erasing it, keep the selector unique and literal, or use the VM explicitly. The dynamic VM fixture remains a separate consumer. This does not change the runtime dispatch tag, the object cache trust model, or the meaning of `as`. Rollback removes the new lowering and returns to the previous unsupported native operation.
