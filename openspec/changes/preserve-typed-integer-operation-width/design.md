## Context

The binary checker passes the expected type to both operands for literals.
A typed parameter also goes through coercion. By the time numeric_result
chooses the operation, two int8 parameters can both look like int64.

## Decisions

1. Treat a wider integer operand expectation as a hint only for already
   concrete, same-family scalar integers in +, -, *, / and %. A literal
   still receives its contextual type. A truly wider input cannot bypass
   narrowing rejection. Do not relax the signed/unsigned boundary.
2. Reuse numeric_result for the common width. Compute::lower captures that
   width before the surrounding expression is coerced. This preserves
   intermediate operations without adding evaluation passes or changing
   operand order.
3. The ordinary VM uses Compute.integer; native emission already wraps the
   checked word. The private register path still requires verified equal
   input and destination widths. Do not relax that verifier or assume every
   widened return is register eligible.

## Boundaries

No new behavior for standalone unary contexts, compound updates, comparisons,
shift builtins, floating arithmetic, integer literal inference, constant-call
eligibility or erased/generic value conversions. No machine code, host,
runtime or policy change. Rebuild programs that relied on early widening;
cast one operand first to request a wide operation explicitly.
