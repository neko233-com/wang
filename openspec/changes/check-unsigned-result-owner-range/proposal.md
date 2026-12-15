## Why

The existing Win64 local strong Result proof covers signed ranges. Unsigned game and application counters already have a checked range representation, but accepting their width alone would bypass the existing copied-argument and immutable-local obligations.

## What Changes

- Certify one top-level, nonnested exclusive uint32 or uint64 range with two exact same-width immutable formal bounds.
- Admit only one exact checked cursor/formal equality or inequality as a Bool argument to the original private synchronous Result leaf. All existing owner, leaf, cleanup and no-escape checks still apply.
- Do not admit other unsigned reads, aliases, casts, helper calls, general loop scopes, or callback/task paths.

## Capabilities

### Modified Capabilities

- `ownership-memory`: add this narrowly certified Win64 unsigned range case without changing the signed rule.

## Impact

Private Win64 AOT local-strong admission and compiler-only tests. No emitter, VM, runtime, ABI, allocator or general copied-scalar change.
