## Why

The NoPanic verifier wrongly applies the integer nonzero-denominator test to checked float32 and float64 division and remainder. Legitimate game normalization and phase-wrap helpers fail checking even though their existing IEEE behavior does not execute a Wang failure.

## What changes

Recognize only checked floating division/remainder and the corresponding local compound assignments in NoPanic. Keep recursive checking of operands and direct callees.

## Capabilities

### Modified Capabilities

- `effect-contracts`: distinguish nontrapping floating arithmetic from checked integer division and NaN-sensitive ordering.

## Impact

Static effect checker, docs and focused tests. No change to rounding, floating operations, dynamic conversion, runtime, backend or public ABI.
