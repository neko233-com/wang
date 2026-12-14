## Decisions

Only direct, synchronous, non-generic, unannotated Wang free functions can
have `var` parameters. The class must satisfy the existing shallow transfer
shape: scalar, enum or string fields. Each actual is a fresh, unexposed,
exactly typed local binding or still-owned `take` parameter. Argument
typing checks the pre-coercion type so erased values cannot recover proof.

The shared call plan reserves an accepted var binding as its argument is
evaluated. The reservation covers all later actuals and nested operand
evaluation for that call; earlier copied scalar field values are allowed.
The existing flow intersects uniqueness over incoming paths. Scope-local
reservations end after the operand list; a successful borrow never moves
or invalidates the caller's handle.

The whole mutable formal may not be evaluated, including return, retention,
erasure, method/foreign dispatch, or forwarding. Only its own field reads
and writes are supported. Do not infer arbitrary helper effects. A `var`
definition is not a detached/scoped task target, native object export or
host-call entry. A proven direct call inside a checked task may observe that
task's existing terminal cleanup. Default ordinary semantics are unchanged.
