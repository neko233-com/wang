## Decisions

- Borrow the checked match expression like the checked call instructions. Define length requirements and sequence index positions once. Ignore wildcard positions without materializing a slice or building a parallel syntax tree.
- Both execution backends and native retention consume the plan in source order. Failed pattern or guard does not execute its result.
- Native calls and match results share the checked operand conversion helper; a literal already materialized as float must not be converted a second time. Runtime value representation, checker coverage and parser remain unchanged.

## Boundaries

Standalone Windows differential only; no new guarantee for target binaries or invalid foreign values. General native unwinding remains separate.
