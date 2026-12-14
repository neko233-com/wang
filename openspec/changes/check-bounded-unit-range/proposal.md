## Why

The checked selection graphs cannot authorize a backedge. A repeated wait on the same captured task has one static expression but multiple dynamic deliveries. A guarded exit must not be inferred from the packed graph, which is identical for guarded and exhausted ranges with the same bounds.

## What Changes

- Admit a structurally checked exclusive `0..N` range with a single fixed awaited task and no general store. Verify both an exhaustion-only form and a distinct single-guard form.
- Preserve the shadowed signed induction binding, outer payload and retained owner. Reprove guard effects, cleanup reachability, source IDs, typed arithmetic and immutable direct entry on a cold check.
- Keep legacy controls intact, with separate ordinary Unit conversions and directed rejection tests.

## Capabilities

### Modified Capabilities

- `async-await`: bounded typed Unit rearm and guard-controlled convergence.

## Impact

Isolated Windows compiler and matching runtime only. No new public launch API, serialized continuation, checked archive format or default change. No mutable accumulator, alternating target or arbitrary range body.
