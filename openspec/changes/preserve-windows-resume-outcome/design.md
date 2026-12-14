## Context

The VM already distinguishes terminal outcomes and refused cycles on its resume queue. The freestanding Windows runtime wrote an integer boolean into the frame on both publication and registration. A late lookup cannot reliably recover the event claimed by that ticket.

## Goals / Non-Goals

Keep the target's frozen outcome through dispatch, once per checked wait, without changing the generated three-argument callback or release-only selector. No change to hosted overrides, task lifetimes, the public Join contract, typed payloads or language checks.

## Decisions

- Under the same heap gate, a single terminal mapper reads the final failure/cancellation flags after child drain. Both late registration and wakeup of a dormant waiter use it. A refused cycle never marks its target terminal.
- The private Win64 frame stores Waiting, Start, Completed, Cancelled, Failed or Cycle. A cancelled waiter on a pending target has no delivery: dispatch discards it through the existing cleanup path. No target cancellation is fabricated.
- Only a worker that owns the ticket consumes it. It clears the delivery before invoking the old callback. Waiting, duplicates, invalid PCs and misplaced Start cannot invoke a body. A deadline prologue still receives PC 0 and zero; discard remains the separate existing release callback (2). The current checked Join translates only Completed to true.
- Restrict file ownership to the freestanding sections of `crates/wang-aot/src/runtime.c`, its tracked Win64 object, the Windows-only C fixture, this change and the native semantics note in `docs/resumable-task-join.md`.

## Risks / Trade-offs

Source and PE output alone cannot distinguish three different false causes. The C fixture includes the real production implementation and checks private ticket values and callback count without a new exported test hook. The ordinary Wang fixtures exercise actual scheduling, cancellation and the in-tree PE linker. No claim is made for generalized async or hosted runtime parity of private representations.
