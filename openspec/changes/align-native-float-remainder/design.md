## Decisions

- Represent every nonzero finite magnitude as an integer significand and base-two exponent. Shift/subtract with exact integers while aligning exponents, then normalize and reassemble the exact remainder with the dividend sign. Do not compute and round a floating quotient.
- The helper is shared by freestanding and hosted builds and is imported only from compiled modulo expressions. No CRT fmod call, target-specific assembly, new dependencies or Math-package requirement.
- The VM oracles are Rust f64 remainder and its existing float32 rounding. Canonicalize only NaN payloads to a positive quiet NaN for portable numeric bit observations.

## Evidence

Check exact binary64 bits against Rust independently of text formatting; run real Windows VM and Cranelift artifacts on positive, extreme, nonfinite and randomized finite inputs. Other OSes need their own release gates.
