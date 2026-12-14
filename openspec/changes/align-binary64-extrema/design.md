## Context

The checker admits two float64 arguments for these functions. Existing Float64FromBits and Float64ToBits canonicalize numeric NaNs. Public ordered comparison operators diagnose NaN; numeric extrema are separate builtins and must not use those operators in a Wang wrapper.

## Goals / Non-Goals

- Give scalar extrema stable observed bits for one or two missing samples, zeros and ordinary numeric arguments.
- Preserve all other math functions, comparison operators and native targets. No general strict floating-point mode, SIMD, FMA, reassociation, NaN payload transport or cross-platform result is claimed.

## Decisions

1. Keep the VM's floating-point extrema for non-zero-pair arguments. Only when both magnitudes are zero, combine sign bits using OR for minimum and AND for maximum. This also preserves equal signs.
2. In the freestanding Win64 path select the other operand on NaN before comparing. Use the same zero sign rule, reusing the freestanding bit helpers. Return an original operand for all other values. Do not change hosted or other native builds.
3. Use a fixed Wang fixture with a 16 by 16 matrix and two ordered sample-range folds. The Rust oracle uses no floating operations: classify NaNs by magnitude, invert all bits for negative inputs and set the high bit for nonnegative inputs to produce ascending unsigned keys. Compare the full decimal uint64 output, including line endings. The source is removed from private scratch storage before loading the copied archive from a separate directory with a fresh Wang home.

## Risks / Trade-offs

Some callers may have observed the old argument-order-dependent behavior. The documentation gives the replacement rule; callers needing to carry an authored NaN payload should keep integer bits or bytes. These examples do not test changes to host floating-point control settings.
