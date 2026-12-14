## Context

A child awaits the first Task before registering one nested observer against the second. The observer panics, but its independent ordinary sibling still needs the driver's signal. Aggregating early or cancelling the sibling would hide that distinction.

## Decisions

- Recheck the exact checked driver, callback, channel creators, ordered Send receiver and operand IDs, sibling FnRef, captures and release sites. Scope and sibling are private entries. No new user-facing launcher.
- Private map 0x20a1 binds two real Tasks, the sibling's own gate and the cap-2 transport. A compiler-only sibling thunk identity authenticates the ordinary linked launch. This variant has neither an Arc nor a cancellation token. The one-site branch uses the Task pair mask without an announcement capture. The prior three-slot 0x2099 announcement protocol remains disjoint. A third exact role map, 0x2088, supplies only the driver's fresh ready and target gates. This job remains unlinked and has no token. Only its tagged worker and the certified sibling distinguish an aborted empty gate from a normal release in the epilogue; an ordinary Receive is unchanged.
- The scoped sender owns a single uncommitted handle at a time. A successful first publication irreversibly clears that slot before the sibling can launch. Only the current uncommitted registration is cancelled on early exit; closing a channel preserves buffered handles.
- Only a Ready callback may register its slot-one observer. The first task, external target and ordinary sibling remain separate. The existing descendant drain and failure precedence decide terminal state.
- Until each certified release, guard only the driver's own gate. On failure close it; never synthesize the success value. Report the original error, not a cleanup result. Roll back compiler and runtime together.

## Non-goals

No general multi-producer queue, implicit task grouping, ancestor projections or broad root recovery.
