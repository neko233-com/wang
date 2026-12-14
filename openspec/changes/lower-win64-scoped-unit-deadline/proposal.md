## Why

A synchronous scene can hand its caller an observation of a timer-backed activation. That handle does not own the timer or transfer parentage. The pre-existing service timer in the root must survive scene cancellation.

## What Changes

- Lower only the checked scoped owner, single bound activation and exclusive report handoff.
- Reuse the local deadline prologue, real Unit delivery, worker release and existing timer reactor.
- Keep the admission proof private and consume it before queueing. Check rejection of non-scoped entry and stale authority.

## Capabilities

### Modified Capabilities

- `async-await`: checked scoped Unit deadline handoff on Win64.

## Impact

Compiler-gated Win64 lowering and its private runtime only. No new runtime symbol, slot, public ABI, CLI switch, archive variant, public language surface, timer pool or default enablement.
