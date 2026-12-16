## Design

Construct the opcode from checked Call resolution and nominal Task type. Project one operand (the method receiver or the existing static function's sole argument) and the original call span. VM and Cranelift each evaluate that operand once and use the same existing blocking join delivery boundary. User-defined and collection Join retain generic synchronous await.

There are no resumable frames, subscriptions, new syntax or scheduler behavior in this change. Stable behavior is runtime equivalence, not a serialized executable IR promise.

## Separate future endpoint for scheduled typed results (planned)

This is not an extension of the blocking Join lowering above. The checked
`CheckedTypedLaunch` and `CheckedTypedAwait` records and existing one-shot Int32
root prove only their exact producer/consumer sites. The sealed Win64 native
root submits one worker and synchronously observes its private ticket.
Neither root implementation is a general scheduled typed endpoint.

The planned endpoint should bind these roles before either VM or Cranelift
runs the caller:

- **Caller and callee proof.** Bind the checked generation, owner/call site,
  exact qualified callee, and capture/result layouts to one checked contract.
  The runtime compares those bindings before admitting work. No guessed
  target, dynamic carrier, Bool Join or capability from a prior generation
  can satisfy the proof.
- **Admission and custody.** Stage the captures in checked order. Only an
  accepted offer transfers them to a scheduler-owned activation. Refusal
  releases only initialized staging, exactly once, with no worker or
  result exposed. The consumer receives an independent observer, not
  ownership of the scheduled activation or its captures.
- **Suspend and deliver.** A checked await registers its exact continuation
  with that observer, or consumes an already-published terminal. A pending
  await gives the worker slot back. Publish one tagged Completed, Failed, or
  Cancelled outcome only after the settled activation releases its local
  ownership and drains linked descendants. Only Completed carries a checked
  result. Resume at most once; late duplicates and revoked generations
  cannot deliver into the resumed caller.

Before enabling a new route, verify the same acceptance/refusal, parked slot,
terminal ordering and result ownership in the VM and real standalone Win64
output. Keep unsupported paths denied without fallback. This plan defines no
stable host/C ABI or serialized frame format, and does not enable typed
scheduling, ABI 2, hosted linking or other platforms.
