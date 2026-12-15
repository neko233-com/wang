## Decision

Use the checked source declaration for mutability and the executable statement tree for store locations. Pair each local declaration with its initializer ID. Check every statement, including both branch arms, nested blocks, range bodies and the suffix after a transfer. Require fresh signed 64-bit constructors for owner bindings and a plain local set with the same checked type. Accept only a same-family constructor or a zero-argument built-in Clone on a live local owner. Cross-check the binding ID and active Cranelift variable at each write. Unsupported bodies retain the original native assignment rejection.

The proof accepts scalar parameters and only copied scalar expressions, direct built-in observations, local downgrades, assertions, structured control flow and scalar, void or weak returns. Reject tasks, function references, owner aliases, stores through other places, forwarding and unknown calls. This is a conservative per-body proof, not a general escape analysis.

## Cleanup

Keep one cleanup entry per owned slot. Acquire the new word first: a constructor may still need the old payload and Clone may designate the same allocation. Install the word, then release the displaced reference. No extra retain is needed for the result of either operation. At scope exit, resolve the variable using the current control-flow path. Range jumps clean the body suffix, not the enclosing owner. Before a weak return, the existing return path already owns its observer. This adds no new C calls or stack layout requirement beyond the existing ownership operations.

## Limits

Only ordinary default Win64 self-linked programs without plugins, not a native test entry, Hosted backend, asynchronous image or cross-target emitter. No arbitrary aliasing, optional-owner stores, interprocedural transfers, panic cleanup, physical reclamation or performance claim.
