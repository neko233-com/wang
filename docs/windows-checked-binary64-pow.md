# Checked dynamic binary64 power on Windows

For the already checked Math.Pow(base, exponent) call, the VM and Cranelift
evaluate the base and exponent once, in that order. The deterministic branch
uses binary64 words rather than a host pow call:

- An exponent of either signed zero or a base of +1 returns +1, including
  when the other operand is NaN. Other NaNs propagate as a quiet NaN.
- When the exponent is infinite, the magnitude of the base relative to one
  selects +0, +1, or +infinity. For a zero or infinite base and a finite
  nonzero exponent, only an odd integral exponent keeps a negative sign.
- A finite negative nonzero base with a finite nonintegral exponent is
  outside the real domain. With an integral exponent, any exact power-of-two
  base (including a one-bit subnormal) yields exact normal/subnormal words,
  signed zero for underflow, or signed infinity for overflow. The sign is
  based on the exponent's actual binary64 parity rather than a narrowed
  integer conversion. An exponent of magnitude greater than 2048 is not
  multiplied: for a non-unit dyad the product's sign alone determines
  overflow or underflow; a unit base still uses parity.

Other finite cases, including an ordinary nondyadic base or a positive dyad
with a nonintegral exponent, retain each backend's existing implementation.
This is not an exactness claim for general pow, a NaN payload contract, or a
dynamic float text/CRT change. No runtime asset, calling convention, or
ambient floating-point settings change.

Focused proof (pending): run the checked-dynamic-float64-pow fixture in source
VM, a freshly built ABI2 package in a source-free directory, and the actual
no-plugin Windows x64 native executable from the same adapter. The exact
stdout is the lines 10 and 20 followed by twenty true lines (106 bytes).
The selected Rust checks compare independent binary64 words and verify that
the x64 object keeps just one finite fallback relocation for the fixture.
