## Baseline

At 8f11910 the annotated normalization/phase-wrap fixture was rejected by both ordinary check and build. The otherwise identical source VM and actual default Win64 PE completed with infinity, canonical NaN and signed-zero results, including zero divisors.

## Decision

Require a checked floating Compute operation and admitted floating operands/result for binary division or remainder. For local compound assignment, reuse the checked concrete floating destination and RHS. Continue walking both expressions, callees and all branches; integer division still uses its existing bound proof, and float ordered comparison can still fail on NaN. NoPanic does not imply a finite result. No VM or native code change.
