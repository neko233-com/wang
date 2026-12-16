# Ordinary Task observer carrier migration: source boundary

The threaded VM still emits ordinary Task as an Obj with the runtime Task
key and a numeric ID. Cloning that Value can share its object, but no
logical TaskSlot owner is transferred. PayloadCopy / SendValue can carry
that ID through task arguments, channel payloads and copied containers;
reconstruction creates another nominal object, not a pin to the original
slot. Rust hosts can also retain a Value. Finishing work, draining the pool,
or observing no VM-local aliases therefore does not authorize removing a
published registry record.

The versioned Embed C ABI (including .NET consumers) has no Task ownership
handle. Typed Task signatures and actual runtime resource values are
refused by the values/callback/invocation boundary, and container/tag
inspection does not transfer a Task owner. Preserve that refusal: do not
reinterpret WangValue numeric/Obj tags as handles. If host observer access
is ever required, use an explicit future contract, not this migration.

AOT is independent of Rust Value. Ordinary Win64 FS and hosted C runtimes
use machine-width words referring to their own task records. The AOT
ordinary Task calls have I64 handle parameters. Scalar width alone proves
no observer lifetime; the native compiler/runtime need their own checked
retention/release protocol for local copies, direct calls/returns,
captures, parked observers and supported opaque transport, or must refuse
unsupported escape routes. A Rust task record or its ID cannot be reused
as a native observer capability. This change does not modify that ABI.

Sequence before reclamation:

1. Keep publication and scheduler authority separate. Pass the original
   producer/cancellation identity across real handoff; verify terminal,
   waiter, parent, and scheduler acknowledgement independently.
2. Prove every permitted VM observer-bearing route holds an exact slot
   pin (direct values, locals, supported storage/captures and in-flight
   waits). Deny unproved erasure/serialization/host crossings. Preserve
   existing ineligible carriers in a separate namespace/policy until
   the migration is complete; do not change their lifetime silently.
3. Only after default VM and each promised native carrier prove observed
   alias lifetime and exact retirement, evaluate bounded real reclamation:
   generation/non-reuse rules, stale rejection, no numeric fallback,
   stable effect order and one terminal result. Embed refusal must remain
   proven; no public typed Task contract is introduced here.

This precursor changes only the existing ordinary Join handoff: its parked
producer supplies the original cancellation to registration instead of
looking up its own numeric ID again. The target's validated observation
pin, weak link, cancellation recheck and resume behavior are unchanged.
Explicit resumable admission keeps its prior indexed path. Existing
ordinary cancellation/peer-alias fixtures cover registration and retirement
without changing the numeric registry. No new executable or data sample
is needed; actual regression is pending.
