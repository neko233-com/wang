## Why

The self-linked Win64 `wang_ownership` stores one contiguous backing array per
live Arena. With 8-byte slots, the 33rd element grows it from 256 to 512 bytes.
The ordinary freestanding heap records a logical free for its largest class
without actually recycling that class. Repeated growth and End can retain every
large historical array despite a zero length and balanced logical counters.

## What Changes

- Use one paired, private process-heap allocator for the complete slot array on
  freestanding Win64, including its first two sizes. Preserve the existing frame
  descriptor, reference index, owner cleanup and post-End guards.
- Check doubling and byte counts, allocate and copy before replacing an array.
  End and final owner cleanup return the backing independently of lingering refs.
- Prove allocation ownership and bounded outstanding bytes by intercepting the
  concrete allocator only in a private test translation unit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ownership-memory`: define the Win64 self-linked R7 slot backing lifetime.

## Impact

`crates/wang-aot/src/ownership_runtime.inc` (included by runtime-types),
`crates/wang-aot/tests/fixtures/windows_arena_slots.c`, and this change. The
coordinated VM lane owns the Wang test, canonical specification and ownership
guide. No source-language changes, generated ABI changes, per-reference storage
changes, global heap policy or generic statistics-format changes.
