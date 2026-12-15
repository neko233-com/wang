## Context

The checked function's source retains declaration mutability; the executable
IR retains the name and initializer expression ID but not mutability. Local
identifier reads carry their checked type, not a named function resolution.

## Decisions

1. Index only immutable function-valued declarations in the same checked
   function. During the existing IR traversal, require both the initializer
   ID and bound name to match. Scanning declarations alone adds no calls.
2. Evaluate the right-hand side first. A resolved function reference or a
   currently visible, function-typed local with a proven target supplies the
   function identity. Snapshot that target rather than looking up the source
   name later. Unknown and mutable function bindings mask older bindings.
   Restore the outer scope even after a return or loop transfer.
3. Use the existing synchronous array, List and ReadOnlyList query checks,
   empty-receiver exclusions, call worklist and global ranks. No facts pass
   from a caller's local names to a callee's parameters. This does not infer
   arbitrary dynamic calls, mutable value flow or interface arguments.

## Delivery

Only the global initialization scan changes in production. The checker-only
fixtures, language reference and language-core requirement belong to this
change. Revert the local tracking and its fixtures together to roll back.
