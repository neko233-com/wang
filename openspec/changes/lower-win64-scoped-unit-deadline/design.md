## Context

E2 direct activations have two signal arms and three Join receipts; E3 is not a new direct root invocation. Its single Ready effect and bound task report belong to a synchronous private scope.

## Goals / Non-Goals

Authenticate the parent, child, capture order, producer and report identity. Preserve all legacy timer, token and unrelated Task entries. This is not general nested async, shared output or general resource cleanup.

## Decisions

- Reuse the tagged context and bound child publication; no second transport or worker pool. The private 0x24e1 descriptor names delay, report, effects and retained owner slots (0,3,2,1). The generated resume address is data in the existing compiler-only identity slot, never a source-level pointer.
- The only scoped local route carries admission bit 44 with 38+40, no selector/edge. The existing linked child record retains the parent and a private phase, not the temporary callback context. Release-only control 2 and terminal controls 3/4/5 remain disjoint.
- A real capacity-failed task can be published. A hard registration rejection releases the speculative activation owner and closes the private report without sending zero. Parent and activation Arc leases are separate.
- A pre-existing root timer is not captured. Only the activation worker produces the linked timer under its own TLS.

## Risks / Trade-offs

The two shapes share a post-admission route. Both compiler proof and actual current parent are checked before capture ownership transfer; an already-emitted thunk alone conveys no authority. Worker exit and release ordering need a gated native run, not just a compile test.
