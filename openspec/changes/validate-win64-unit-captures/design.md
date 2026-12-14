## Context

The checked plan identifies the argument count and live slots; the ordinary packed Task mask identifies only Task handles. A fixed-width Win64 call always passes four raw words, so a valid zero scalar cannot be used to infer arity.

## Goals / Non-Goals

Use the current scalar bits, channel handles, Arc retain/release callbacks, and worker leases. Do not modify the scheduler, registered Task lookup, shared IR, signed-child or public calling conventions.

## Decisions

1. The shared Unit proof authenticates the target and first and only wait, PC 1, Stop, no spills. Recheck the fixed capture matrix before evaluating arguments: Task, Channel or retained Arc, optional scalar or retained Arc, optional scalar. Reject a parameter-count mismatch or overflow before indexing the four words.
2. The IR target word stays `1 << 16`. Bits 0–15 are selectors, 16–19 the Task mask, 20–23 trips, 24–29 alternate PC and slot, 30–37 schedule. Standalone bits 38 and 39 still denote the produced deadline and signed child. Edges have their own word.
3. Only the generated Win64 Unit call sets bit 40. For registration only, bits 41–42 store (capture count minus two) and bit 43 marks a required non-null Arc at zero-based slot 2. Count code 3, any other bit, missing mandatory handle, owner outside the declared width, null owner or nonzero unused word must reject before ownership transfers.
4. Consume bits 41–43 after admission. Validate the ordinary selector as before; the resident frame retains only bit 40 and the slot-zero task mask. Never reinterpret this evidence as a task ID, data tag, edge or release selector.

## Risks / Trade-offs

A stale runtime must not be used with a new compiler. Rebuild the embedded COFF in the coordinated tree. The local C probe proves the private receipt transport and dispatcher, not that generated Wang Arc code balances references. Keep the matching compiler and object together for rollback.

## Ownership

Native lane: `crates/wang-aot/src/{typed_unit.rs,lib.rs,runtime.c}`, `crates/wang-aot/tests/fixtures/windows_unit_captures.c` and this change. The checker and VM lanes own shared proof and source fixtures. Integration owns object regeneration and focused generated-image checks.
