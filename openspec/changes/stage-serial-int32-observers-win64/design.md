## Context

Use the v1 contract in docs/ordinary-async-two-child-proposal.md at e028afca.
Two real producers share a single checked consumer frame. Old control 2 is
not an invocation token. Failure aggregation is not an external stop request.

## Goals / Non-Goals

Keep the existing bounded queue, cancellation lists, TLS and terminal gate.
Do not add general await, extra continuation capacity, a public callback ABI,
Channel ownership or persistence of a machine frame.

## Decisions

- A private task-side descriptor distinguishes S3 from the old three-argument
  callback. Only the opt-in freestanding image compiles the new code.
- A fresh nonwrapping lease authorizes one worker-local raw copy and independent
  stage. Validate the current TLS descriptor and supplied addresses before
  inspecting trusted storage. Only an exact terminal child may be consumed.
- Consume revokes logical delivery only. Keep the pinned old record and all
  committed slots until a successful protected swap or final cleanup.
  Check the fresh masks, canonical widths and carried values before linking.
- A new child has distinct scheduler and observer pins. Arm the waiter inside
  the same gate as cancellation before releasing the child to dispatch.
  A real admission failure still goes through ordinary terminal publication.
- C owns cleanup of scalar storage, not the borrowed Channel. The leaf has
  independent state while its owner is cancelled and the waiter unindexed.
  No release-only callback can run user code or replay a prefix.

## Risks / Trade-offs

Two new symbols plus the starter are required as one set; absent symbols
must fail at link time. The existing process-lifetime root Task handle remains.
The native compiler supplies the checked callback and Channel, not user words.
Machine code or raw handles from arbitrary external callers are not supported.

## Migration Plan

Keep this image private. Roll back to S2 and its matching compiler/runtime
together. No default object or cache version is changed by this lane.
