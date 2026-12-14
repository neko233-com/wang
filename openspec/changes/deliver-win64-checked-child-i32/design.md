## Context

The ordinary Join path intentionally projects the target's exact terminal cause to a Bool. A typed consumer instead needs its own authenticated site, nominal outcome and payload. The frontend certifies one signed leaf with a single immediate await; the VM and archive must recognize the same semantics.

## Goals / Non-Goals

Keep the default checked language unchanged outside the coordinated compiler variant. Do not launch inline, introduce a second scheduler, expose a producer handle, or recover an outcome by polling a registry. No arbitrary spills, public discriminants, generic returns, hosted execution, I/O or hot frame migration.

## Decisions

- The checked direct consumer calls the existing resumable admission path. Only its one-site plan may select bit 39. The verifier checks the resolved leaf key, producer binding and original operand, await instruction, nominal type, slots, effects and direct start. The private producer PC -1 cannot be requested by user code.
- Caller PC 0 evaluates one signed argument and leaves it in a reserved spill lane. A separate admitted child runs the verified direct leaf on the existing dispatcher. No thread is created for waiting; PC 1 consumes only that exact operand and only once.
- The child is not registered as a public Task. The scheduler and caller each hold one pin. The scheduler releases after cleanup, descendant drain, terminal publication and aggregation. The observer releases on the caller's cleanup path, including early cancellation. Failed allocation before ownership transfer links nothing. Capacity refusal after transfer executes release only, publishes Failed and still contributes to the parent aggregate.
- Both registration orders copy the frozen outcome under the same heap gate. Signed values are staged separately from control. Only Ready carries a payload. Invalid kinds, noncanonical payloads, missing or replayed deliveries and cycles fail closed. The compiler obtains nominal tags from shared checked descriptors, not C tag words.

## Risks / Trade-offs

Private slot conventions must match the compiler. Frame validation and a direct Windows runtime probe cover the boundary independently from source/PE parity. A signed result alone does not cover architecture-wide reclamation: the public caller still has the existing registry lifetime. Archive versioning is owned by the archive lane, not bypassed here.

## Ownership

`crates/wang-aot/src/{lib.rs,typed_child.rs,runtime.c}`, the focused C and CLI tests, this change and the adjacent semantics note. The integrator rebuilds the tracked Win64 runtime from the combined source before testing the self-linked PE.
