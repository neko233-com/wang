# W194: Provably extreme Float64 decimal exponents on Win64

The native dynamic parser now classifies complete, valid scientific decimal tokens only when the significant decimal order proves the result is outside the representable range or below half the least subnormal. This gives signed infinity for order at least 309, signed zero for order at most -325, and preserves the original sign for an all-zero mantissa. It still validates the complete token, including a saturated exponent. Near-boundary orders preserve the previous path; this is not a claim of universally correct decimal rounding.

Foshan rebuilt the normal Types object. The focused positive VM and AOT structure cases passed in parallel, then one positive link-only check passed. The recorded original source-free 64-bit Windows executable ran once, produced all 267 expected bytes, exited naturally with code zero and empty stderr, and was reaped. Both private working directories were removed. The test checks signed extremes, saturation, signed zero, and cancellation to a representable value. The near-boundary cases only prove the new classifier does not incorrectly clamp them.

Measured combined source tree: 83dd30f61ff7b1d98c7d19cb6835ab06770285ed, with the three W194 files merged unchanged. No full regression, GitHub Actions or other platforms were tested. Overall estimate: 79.30%; foundational contracts: 7/25.
