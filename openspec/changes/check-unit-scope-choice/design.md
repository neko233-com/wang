## Shared certificate

Base: isolated C1 `cdb77f12dca754d3522fc3b8f1b63cae3a519598`. Neither a name nor a matching signature grants entry.

| Form | Authorized entry | Delivery | Ownership |
|---|---|---|---|
| Inline (C1) | Main or direct range; immutable LaunchScoped binding | Receiver first; direct start is the operand | Existing scope owns child |
| Bound (C2) | Private synchronous (int) driver, only direct statements from main | Start first; next statement sends the same immutable local | Same callback owns child, with retained Arc |
| Resumed starter | Not admitted here | Needs a live parent generation and PC, including nested failure/drain | No root or detached fallback |
| Ancestor wait | Not admitted here | Cycle is a protocol refusal, not a Unit result | No invented Ready, Cancelled or Failed |

The driver creates an external ordinary target, a fresh capacity-one observer channel, an effects channel and an Arc. It creates a fresh cancellation token, initializes one mutable scope handle to the external target, selects between two assignments by a pure integer comparison and immediately receives the observer. Both arms assign the same handle and pass the same callback and argument bindings. Exactly two resolved callback references exist; forbid channel aliases, additional producers or observers, closure and other writes to the handle. Check the entire lexical body including unreachable code.

The bound child has a one-site, zero-spill Unit plan with slots Task, retained Arc<int>, Channel<int>. This layout alone authorizes no start, including in main. The parent has one parameter per role in any order. Its whole body binds once and sends once. C1 stays a single inline expression.

## VM and native contract

1. Resolve `async_scope_for_launch(id)`, require `proof.matches(project)`, and compare `proof.launch(id).worker_ref()` and optional `token()` with the actual operand IDs. LaunchScoped has no user token and is linked. LaunchWith consumes the real token before FnRef, without adopting linked-parent semantics. `parent_slots()` indexes target, transport and effects; `owner_slot()` separately indexes the optional Arc.
2. Bind a private single-use permission to the actual submitted job, parent identity, launch/ref, handles and owner identity. It is neither the user's cancellation token, an invocation-wide cleanup ticket, nor the observer. A host call, an earlier invocation with the same expression IDs and the receiving driver have no such permission.
3. `proof.handoff(&Body)` projects send, receiver, start and operand. Verify all four IDs with `matches_delivery`. Evaluate captures once. If split across binding and Send, also verify the actual registered child handle. For reverse lookup use `async_scope_for_start`, `async_scope_for_send`, `start_id` and `async_scope_for_receive`.
4. Reject failed parent submission before Receive. Lost live permission or pre-commit failure must wake the certified receiver with failure, not null or a fabricated Task. After child registration even a capacity-failed child is a genuine observer to publish once. No republish, cancellation of the independent target, or completion before descendant cleanup.

## Rollback

Drain controlled invocations before reverting compiler and matching runtime together. Keep the original control, ABI2 default compiler and prior isolated C1 bundle. Reject unsupported graphs on cold recheck; never persist expression IDs, rewrite the marker or transfer live permissions.
