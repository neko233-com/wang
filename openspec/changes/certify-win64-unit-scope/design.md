## Context

A private synchronous function receives three arguments and has exactly one statement sending a newly started Unit observer. The checker certifies an exclusive, fresh capacity-one channel and immediate Receive in the owning main block. The worker role order is a checked permutation, not inferred from parameter names.

## Goals / Non-Goals

One scope edge, one observer, one publication and one receiver. Preserve the existing Task registry, child failure precedence, worker admission, dormant cancellation and deadlines. This does not introduce general nested async calls, raw source handles, callback exports or a replacement scheduler.

## Decisions

- Verify the shared proof and launch/FnRef IDs before argument evaluation. Keep the parent symbol local. Check the task permit before thunk cache access and refuse detached, named, direct and read-window entry. The parent body evaluates the receiver and the certified child exactly once.
- Reuse the existing private Win64 task context. The fourth spare argument records the three one-based role indices. Aligned cancellation token handles are zero or pointers, never -1. Only the certified parent uses -1 in the scoped entry; consume it before creating the worker with no token. Reject missing context, invalid role words, unregistered targets and unavailable handoffs. Free the private context on failed dispatch or when the parent body returns.
- Bit 44 is consumed only on the checked one-PC Unit layout with two captures. Bind under the existing heap gate to the current non-detached parent in its open phase, with exactly the registered target and effects channel. Replace the unused context arity with the real child handle. Strip the marker and reuse the familiar dormant waiter and parent graph. A capacity refusal still returns a real Failed handle, so it is sent normally.
- The reserved channel accepts only that parent's single Send of its bound handle. A missing TLS worker, early return or registration failure closes this channel once, cancels an unpublished child if any, and never cancels the external target. Root lowering rejects a null context, task or checked Receive result. Other Receive calls retain their existing semantics.
- No one claims reclamation of ordinary process-lifetime Task records or general channel objects. Allocation assertions isolate just this handoff's parent context, transient frames and failed registrations.

## Risks / Trade-offs

This private compiler and freestanding object must be integrated and reverted together. Only checked contexts, owned channel pointers and generated callbacks cross this boundary. Native OS fault injection exists only in the separate C fixture. The generated executable and cold recheck require separate integration evidence.

## Ownership

Native lane: `crates/wang-aot/src/{lib.rs,typed_scope.rs,runtime.c}`, `crates/wang-aot/tests/fixtures/windows_unit_scope.c`, this change. Shared proof, Wang fixture, VM, archive and integrated object generation belong to their respective lanes.
