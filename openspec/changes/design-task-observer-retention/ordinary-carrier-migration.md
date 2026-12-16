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

## Separate planned typed scheduling contract (not implemented)

The current checked IR types are CheckedTypedLaunch and CheckedTypedAwait:
they bind source site, owner entry, exact worker and one Int32 capture and
result. The VM Grant checks the exact CheckedProject and admits a private
RootThread observer for an adjacent launch/await; the root observes that
ticket synchronously. Standalone typed Win64 probes are also restricted.
These are evidence for a bounded scalar route and not a public generic
task, resumable typed scheduler, or interchange ABI.

The future common checked site descriptor binds one live program generation
to the caller, launch site, exact worker and capture/result layouts. Retain
the generation through physical retirement. Await independently binds this
launch authority, its typed observer and exact continuation shape. Refuse
unknown, obsolete or mismatched descriptors rather than entering Boolean
Join, a numeric slot lookup, or an alternate backend.

Evaluate each capture once in source order. Before admission the caller
offer owns staged captures and supplies their precise rollback; accepting
the offer transfers those captures to one scheduler-owned activation and
returns a distinct typed observer. A rejected offer retires the staging
once, leaves no visible observer/worker, and does not execute the target.
Await atomically either observes a ready terminal or parks a registered
continuation, returning the worker to the pool. Cancellation and completion
compete through that same one-shot registration; a ready fast path cannot
bypass observer identity or ownership.

Publish a typed Completed value, Failed descriptor or Cancelled tag once,
after activation/capture cleanup and required descendant drain. Only the
matching completed observer can consume the checked result; never expose
partial data or reinterpret a Boolean status as payload. Also retire pending
and ready handoffs without disturbing siblings. Physical worker/registration
retirement is a separate obligation from logical terminal status.

Both VM and default AOT need the same checked descriptor + transfer plan
before extending the route. First prove a small exact scalar launch with a
real non-adjacent parked await (or a deterministic ready race), plus refusal,
failure, cancellation and stale/mismatched identity while observing cleanup.
Do not expose a C/.NET Task ABI, promise aggregate layouts, admit hot-reload
handoff or change existing registry reclamation along the way. VM typed
continuation scheduling, native default admission, and cross-backend custody
evidence are all outstanding. No implementation or execution is claimed.

The shared CheckedTypedHandoff checker is a source prerequisite only. It
uses the original executable launch and await nodes visible in the supplied
checked project, binds the resolved worker/capture/result to one exact Int32
value layout, and rejects equal-looking nodes of an independently checked
graph. Rust clones may intentionally share the existing FunctionBody cache;
AST-node equality is not a standalone generation authority and says nothing
about arbitrary cloned or manually spliced host values. The borrowed
descriptor's generation comparison is against its actual CheckedProject;
the VM's runnable grant retains and authenticates the original Arc plus
the exact records. Native uses its original checked compilation input, not
a substitute project or numeric site. Neither path changes a public ABI.
This still does not create a worker activation, observer ticket or
non-adjacent typed continuation.
