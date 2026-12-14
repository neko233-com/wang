## Scope and ownership

The checker owns the checked body, nominal proofs and migrated fixtures. This change owns `wang-aot/src/typed_unit{.rs,/counted.rs}`, bounded validation in `runtime.c` and one C scheduler fixture. Shared verification owns the actual CLI/PE and embedded COFF. The alternate-target and mutable accumulator cases are not accepted here.

## Private descriptor

Only the exact 3-PC, 4-capture, three-Task/Arc route with 0x602 adjacency accepts a signed literal 0..N (1 through 8). The existing low word is 0x70024 | N << 20. Bit 40 identifies Unit, bits 41/42 encode width, 43/44 remain clear, and bit 45 means the checked iteration owns a single guarded break. This last permission is NOT inferred from N. Remove it for common layout validation only after an exact match. Never add it to checked IR, archives or ordinary launches.

## Epochs and cleanup

Slot zero is a signed induction variable, not its same-named outer binding in slot three. Bits one and two are the root Boolean and held Arc. PC1 initializes mask 15 and index zero. Iteration i requires remaining = N-1-i. A repeat advances exactly once, consumes one allowance and keeps mask 15. A natural exit requires i+1=N; a proved break retains i. Both retire only bit zero before PC3. No root writeback is allowed. Each lexical clone dies inside the iteration; only capture and held owner reach release-only dispatch. Cancellation suppresses new waits and does not cancel the target.
