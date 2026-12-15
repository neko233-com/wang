## Shared proof

Alignment is part of the same checked binding as element identity, row count and word stride. The planner accepts alignment 4 or 8 only, exact stride in whole alignment units, and a recursive POD proof over resolved field slots. Equal sizes or display names never authorize storage or mutation. Padding travels as the already normalized record words.

## VM and Win64

Reuse two independent frame areas. Four-byte rows keep the existing word slab. Eight-byte rows use `repr(C, align(8))` pairs, avoiding unsafe slice casts. Leaving a frame truncates both slabs to their own recorded marks; a 3-word parent cannot affect a child row's alignment. The associated binding includes its complete layout. Verify the real VM slab type and base address plus warm retention and unwind.

Win64 uses an explicit sized stack slot and its requested alignment. Before first use of an eight-aligned slot, the generated function checks low address bits and traps if the target violated alignment. Subsequent reads and whole-row writes validate bounds and the same checked layout. Neither backend exposes row addresses to programs.

## Narrow gate

One VM group covers old four-byte paths plus the real nested odd-parent eight-byte path and its cleanup. A consumer uses a stride-16 nested header and a stride-8 wide counter. Exercise source, source-free checked archive and the actual Win64 executable once each, using an already built shared CLI. Strict validation is limited to the change and affected foundation specification.
