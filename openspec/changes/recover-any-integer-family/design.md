## Context

The VM already accepts either integer family when its value fits, but returning the original tag makes a valid target-family comparison inconsistent. Native values use an untagged word. A source-level annotation is not evidence about that word.

## Decisions

1. Core IR owns a signed/unsigned payload and checks its exact mathematical value against the destination. VM accepts only actual Int/UInt values and returns the destination tag. Failures use the existing cast diagnostic.
2. The native function-local proof starts with a checked literal, not an arbitrary constant instruction. Wide unsigned literals require their original checked uint64 constant. Track the actual variable and unchanged SSA definition through direct aliases. A store invalidates the slot. Reject indirect or unproven reads.
3. Recheck the written primitive target and checked operation before contextual widening. Return the original native definition only on a proven fit. Ordinary typed casts keep their wrapping rules.

## Boundaries

No new authority for inferred runtime words, erased container contents, computation results, pointers, booleans, floats, enums or FFI. Typed lists in the healthy fixture are consumers, never evidence. Metadata, caches, ownership, ABI and application assets stay unchanged.
