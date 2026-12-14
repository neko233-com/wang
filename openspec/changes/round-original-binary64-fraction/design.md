## Observed baseline

On exact a811c02 the source VM and regenerated default Win64 PE agree on checked float32 comparisons, including ordered NaN failure. Math.Round disagrees: the immediately smaller neighbor of 0.5 becomes 0 in the VM and 1 in PE. The negative neighbor similarly becomes -0 vs -1, native turns -0 into +0, and 2^52+1 becomes 2^52+2 in PE.

## Decision

Do not add or subtract 0.5 before isolating the integer part. First return signed zero, NaN, infinities and binary64 values whose magnitude is at least 2^52. For the remaining finite values, a truncated int64 conversion is in range and converts back exactly. The difference from that integral part is exact (or the integral part is zero). Compare the fraction to ±0.5, and preserve negative zero explicitly. Keep other conversions, VM behavior, imports and runtime ABI unchanged.
