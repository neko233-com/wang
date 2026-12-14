## Why

S2 proves scalar liveness across only one private int32 delivery. Replaying
that launcher for a second child would reuse the wrong PC, trust a stale
observer and confuse an equal mask with equal definitions.

## What Changes

- Extend only the opt-in int32 consumer with a second unconditional, directly
  bound launch, its immediate await and an exhaustive nominal projection.
- Reprove lexical reads, control intervals and closed failure edges. Describe
  a typed handoff with carry, kill and birth masks, not scalar writes.
- Require independent activation and delivery authority in both runtimes.
  Do not enable a two-site graph on the one-site Win64 interface.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: isolated serial child observation and one protected transfer.

## Impact

Private compiler, VM and Win64 only. Keep default language and public ABI,
the single-site controls, ordinary channels and legacy launch rules. No
conditional suspensions, general nested starts, multiple concurrent
children, mutable spills, new ownership permissions or thread per task.
