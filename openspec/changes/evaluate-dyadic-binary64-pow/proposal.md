## Why

Standalone Win64 integer powers can overflow an intermediate positive power before reciprocating. For example, Math.Pow(4.0, -537.0) should return the least positive binary64 subnormal, not zero.

## What Changes

- Define one exact binary64 subset of the existing checked Math.Pow for normal signed powers of two and bounded integer exponents.
- Construct output words from the exact integral exponent in the VM and Cranelift. Outside the subset preserve the existing backend Math.Pow.
- Add an independent word oracle and an ordinary runtime-operand test through source VM, source-free ABI 2, and default Win64 PE.

## Scope

Core numeric semantics, VM builtin dispatch, Cranelift lowering, and the existing F1 foundation requirement. No general libm convergence, floating deterministic-effect eligibility, SIMD change, archive layout or runtime object rebuild.
