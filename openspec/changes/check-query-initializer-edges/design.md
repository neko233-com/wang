## Context

Global initializers run after the default-slot pass. The checked graph
already follows direct Wang helper calls and reports the first reachable
premature read at the initiating expression. A named query argument is a
function reference, not a call node. Both the VM and AOT synchronously use
it over a snapshot of the sequence.

## Decisions

1. Visit operands first as before. Only a resolved built-in query on an
   array, List or ReadOnlyList with one direct FnRef contributes a callback
   edge. Use the existing synchronous body check, ordered traversal,
   recursion guard, span and notes. No lookup by source name or scanning
   every function-valued operand. A bare reference is not an invocation.
2. Skip known-empty immediate constructors; for a sequence of unknown
   length a callback may run. This is not a flow-sensitive length analysis.
   A local or field may have been mutated through a different name.
3. Give each native byte-buffer global the same empty value as an empty
   binary literal before any explicit initializer. Keep the default alive
   even if a different global retained a view before the slot was rebound.
   A required memview still has no implicit default.
4. Keep both changes separate so query admission and emission of a genuine
   default can be reviewed independently. The healthy consumer tests them
   together; rejection samples are checker inputs only.

## Boundaries

No assumptions about interface dispatch, callback values recovered from
variables, host effects, detached or async bodies. No new nullable syntax,
Option payload, generic dynamic-cast guarantee, ownership transfer, lifetime
reclamation policy or general definite-assignment claim.
