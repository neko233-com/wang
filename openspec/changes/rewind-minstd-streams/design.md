## Context

Every nonzero state below m = 2147483647 has exactly one predecessor because 48271 × 1899818559 = 1 + 42704 × m. This is a reversible replay stream, not an entropy source.

## Decisions

- Share a private square-and-multiply loop between advance and rewind. Restrict the initial multiplier to the two constants at their call sites. Validate state and count before entering the loop. Never negate draws or multiply it by an event count.
- All factors and residues are at most m−1. Their product is at most 4611686009837453316, less than 2^62. Halving a nonnegative signed 64-bit count reaches zero in at most 63 iterations. Working storage is constant.
- Undo successful draws using their raw consumed values, newest first. Do not infer event boundaries from a stream state. Replay requires unchanged bounds, budgets and event order. Invalid raw state remains an error even if no steps were committed.
- Preserve the checked scalar effects; do not assert nonblocking loops or allocation guarantees outside the checked Wang function bodies.

## Validation

Compare known vectors, repeated forward steps, compositions, budget rollback, invalid signed limits and replay. Independently derive reverse states from forward powers with .NET BigInteger.ModPow, using 48271^(m−1) ≡ 1 mod m, not the implementation's inverse constant. Check Windows source VM, cold archive and native output; preserve the old demo stdout.
